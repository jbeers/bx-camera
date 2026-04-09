use matchbox_macros::bx_methods;
use base64::Engine;
#[cfg(target_arch = "wasm32")]
use matchbox_vm::types::{register_wasm_future_thunk, NativeFutureValue};
use matchbox_vm::types::{BxNativeFunction, BxNativeObject, BxVM, BxValue, Tracer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;

mod backend;

#[cfg(target_os = "espidf")]
use backend::esp32 as platform;
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "espidf")))]
use backend::native as platform;
#[cfg(target_arch = "wasm32")]
use backend::wasm as platform;

#[derive(Debug)]
struct CameraError {
    code: BxValue,
    message: BxValue,
    details: BxValue,
}

#[derive(Debug)]
struct CaptureResultObject {
    bytes: BxValue,
    format: BxValue,
    width: BxValue,
    height: BxValue,
    length: BxValue,
}

#[derive(Debug)]
struct CameraObject {
    backend: platform::CameraHandle,
    config: BxValue,
    closed: bool,
}

fn string_value(vm: &mut dyn BxVM, value: impl Into<String>) -> BxValue {
    BxValue::new_ptr(vm.string_new(value.into()))
}

fn struct_value(vm: &mut dyn BxVM) -> usize {
    vm.struct_new()
}

fn get_object_property(name: &str, mappings: &[(&str, BxValue)]) -> BxValue {
    for (key, value) in mappings {
        if key.eq_ignore_ascii_case(name) {
            return *value;
        }
    }
    BxValue::new_null()
}

fn make_camera_error(
    vm: &mut dyn BxVM,
    code: impl Into<String>,
    message: impl Into<String>,
    details: Option<BxValue>,
) -> BxValue {
    let error = CameraError {
        code: string_value(vm, code.into()),
        message: string_value(vm, message.into()),
        details: details.unwrap_or_else(BxValue::new_null),
    };
    BxValue::new_ptr(vm.native_object_new(Rc::new(RefCell::new(error))))
}

fn resolved_future(vm: &mut dyn BxVM, value: BxValue) -> Result<BxValue, String> {
    let future = vm.future_new();
    vm.future_resolve(future, value)?;
    Ok(future)
}

fn rejected_future(vm: &mut dyn BxVM, error: BxValue) -> Result<BxValue, String> {
    let future = vm.future_new();
    vm.future_reject(future, error)?;
    Ok(future)
}

#[cfg(not(target_arch = "wasm32"))]
fn future_from_result<T>(
    vm: &mut dyn BxVM,
    result: Result<T, String>,
    code: &str,
    on_ok: impl FnOnce(&mut dyn BxVM, T) -> Result<BxValue, String>,
) -> Result<BxValue, String> {
    match result {
        Ok(value) => {
            let value = on_ok(vm, value)?;
            resolved_future(vm, value)
        }
        Err(message) => {
            let error = make_camera_error(vm, code, message, None);
            rejected_future(vm, error)
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn wasm_future_from_async<T: 'static>(
    vm: &mut dyn BxVM,
    fut: impl std::future::Future<Output = Result<T, String>> + 'static,
    on_ok: impl FnOnce(&mut dyn BxVM, T) -> Result<BxValue, String> + 'static,
) -> Result<BxValue, String> {
    let handle = vm.native_future_new();
    let future = handle.future();

    spawn_local(async move {
        match fut.await {
            Ok(value) => {
                let thunk_id = register_wasm_future_thunk(Box::new(move |vm| on_ok(vm, value)));
                let _ = handle.resolve_wasm_thunk(thunk_id);
            }
            Err(message) => {
                let _ = handle.reject(NativeFutureValue::Error { message });
            }
        }
    });

    Ok(future)
}

fn parse_i32(_vm: &dyn BxVM, value: BxValue, name: &str) -> Result<i32, String> {
    let number = value.as_number();
    if !number.is_finite() {
        return Err(format!("{} must be numeric", name));
    }
    Ok(number as i32)
}

fn parse_u32(vm: &dyn BxVM, value: BxValue, name: &str) -> Result<u32, String> {
    let _ = vm;
    let number = value.as_number();
    if !number.is_finite() || number < 0.0 {
        return Err(format!("{} must be a non-negative number", name));
    }
    Ok(number as u32)
}

fn parse_optional_pin(vm: &dyn BxVM, pins_id: usize, key: &str) -> Result<i32, String> {
    if !vm.struct_key_exists(pins_id, key) {
        return Err(format!("pins.{} is required", key));
    }
    let value = vm.struct_get(pins_id, key);
    if value.is_null() {
        Ok(-1)
    } else {
        parse_i32(vm, value, &format!("pins.{}", key))
    }
}

fn parse_optional_u32_field(vm: &dyn BxVM, id: usize, key: &str) -> Result<Option<u32>, String> {
    if vm.struct_key_exists(id, key) {
        Ok(Some(parse_u32(vm, vm.struct_get(id, key), key)?))
    } else {
        Ok(None)
    }
}

fn normalize_frame_size(input: &str) -> String {
    input.trim().to_ascii_lowercase()
}

fn normalize_pixel_format(input: &str) -> String {
    input.trim().to_ascii_lowercase()
}

fn make_pins_value(vm: &mut dyn BxVM, pins: &platform::CameraPins) -> BxValue {
    let id = struct_value(vm);
    let entries = [
        ("pin_pwdn", pins.pin_pwdn),
        ("pin_reset", pins.pin_reset),
        ("pin_xclk", pins.pin_xclk),
        ("pin_siod", pins.pin_siod),
        ("pin_sioc", pins.pin_sioc),
        ("pin_d0", pins.pin_d0),
        ("pin_d1", pins.pin_d1),
        ("pin_d2", pins.pin_d2),
        ("pin_d3", pins.pin_d3),
        ("pin_d4", pins.pin_d4),
        ("pin_d5", pins.pin_d5),
        ("pin_d6", pins.pin_d6),
        ("pin_d7", pins.pin_d7),
        ("pin_vsync", pins.pin_vsync),
        ("pin_href", pins.pin_href),
        ("pin_pclk", pins.pin_pclk),
    ];
    for (key, value) in entries {
        if value < 0 {
            vm.struct_set(id, key, BxValue::new_null());
        } else {
            vm.struct_set(id, key, BxValue::new_number(value as f64));
        }
    }
    BxValue::new_ptr(id)
}

fn make_config_value(vm: &mut dyn BxVM, options: &platform::OpenOptions) -> BxValue {
    let id = struct_value(vm);
    let pins_value = if let Some(pins) = &options.pins {
        make_pins_value(vm, pins)
    } else {
        BxValue::new_null()
    };
    let frame_size_value = string_value(vm, options.frame_size.clone());
    let pixel_format_value = string_value(vm, options.pixel_format.clone());
    if let Some(pins) = &options.pins {
        let _ = pins;
    }
    vm.struct_set(id, "pins", pins_value);
    vm.struct_set(id, "frameSize", frame_size_value);
    vm.struct_set(id, "pixelFormat", pixel_format_value);
    vm.struct_set(
        id,
        "jpegQuality",
        BxValue::new_number(options.jpeg_quality as f64),
    );
    vm.struct_set(id, "fbCount", BxValue::new_number(options.fb_count as f64));
    vm.struct_set(
        id,
        "xclkFrequency",
        BxValue::new_number(options.xclk_frequency as f64),
    );
    vm.struct_set(
        id,
        "brightness",
        BxValue::new_number(options.brightness as f64),
    );
    vm.struct_set(id, "contrast", BxValue::new_number(options.contrast as f64));
    vm.struct_set(
        id,
        "saturation",
        BxValue::new_number(options.saturation as f64),
    );
    vm.struct_set(id, "hmirror", BxValue::new_bool(options.hmirror));
    vm.struct_set(id, "vflip", BxValue::new_bool(options.vflip));
    if let Some(width) = options.width {
        vm.struct_set(id, "width", BxValue::new_number(width as f64));
    } else {
        vm.struct_set(id, "width", BxValue::new_null());
    }
    if let Some(height) = options.height {
        vm.struct_set(id, "height", BxValue::new_number(height as f64));
    } else {
        vm.struct_set(id, "height", BxValue::new_null());
    }
    BxValue::new_ptr(id)
}

fn parse_open_options(
    vm: &mut dyn BxVM,
    value: BxValue,
) -> Result<(platform::OpenOptions, BxValue), String> {
    let id = value
        .as_gc_id()
        .ok_or_else(|| "camera.open() expects a config struct".to_string())?;

    let frame_size = if vm.struct_key_exists(id, "frameSize") {
        normalize_frame_size(&vm.to_string(vm.struct_get(id, "frameSize")))
    } else {
        "svga".to_string()
    };
    let pixel_format = if vm.struct_key_exists(id, "pixelFormat") {
        normalize_pixel_format(&vm.to_string(vm.struct_get(id, "pixelFormat")))
    } else {
        "jpeg".to_string()
    };
    let jpeg_quality = if vm.struct_key_exists(id, "jpegQuality") {
        parse_i32(vm, vm.struct_get(id, "jpegQuality"), "jpegQuality")?
    } else {
        12
    };
    let fb_count = if vm.struct_key_exists(id, "fbCount") {
        parse_i32(vm, vm.struct_get(id, "fbCount"), "fbCount")?
    } else {
        1
    };
    let xclk_frequency = if vm.struct_key_exists(id, "xclkFrequency") {
        parse_u32(vm, vm.struct_get(id, "xclkFrequency"), "xclkFrequency")?
    } else {
        20_000_000
    };
    let brightness = if vm.struct_key_exists(id, "brightness") {
        parse_i32(vm, vm.struct_get(id, "brightness"), "brightness")?
    } else {
        0
    };
    let contrast = if vm.struct_key_exists(id, "contrast") {
        parse_i32(vm, vm.struct_get(id, "contrast"), "contrast")?
    } else {
        0
    };
    let saturation = if vm.struct_key_exists(id, "saturation") {
        parse_i32(vm, vm.struct_get(id, "saturation"), "saturation")?
    } else {
        0
    };
    let hmirror = if vm.struct_key_exists(id, "hmirror") {
        vm.struct_get(id, "hmirror").as_bool()
    } else {
        false
    };
    let vflip = if vm.struct_key_exists(id, "vflip") {
        vm.struct_get(id, "vflip").as_bool()
    } else {
        false
    };
    let width = parse_optional_u32_field(vm, id, "width")?;
    let height = parse_optional_u32_field(vm, id, "height")?;

    let pins = if vm.struct_key_exists(id, "pins") && !vm.struct_get(id, "pins").is_null() {
        let pins_id = vm
            .struct_get(id, "pins")
            .as_gc_id()
            .ok_or_else(|| "pins must be a struct".to_string())?;
        Some(platform::CameraPins {
            pin_pwdn: parse_optional_pin(vm, pins_id, "pin_pwdn")?,
            pin_reset: parse_optional_pin(vm, pins_id, "pin_reset")?,
            pin_xclk: parse_optional_pin(vm, pins_id, "pin_xclk")?,
            pin_siod: parse_optional_pin(vm, pins_id, "pin_siod")?,
            pin_sioc: parse_optional_pin(vm, pins_id, "pin_sioc")?,
            pin_d0: parse_optional_pin(vm, pins_id, "pin_d0")?,
            pin_d1: parse_optional_pin(vm, pins_id, "pin_d1")?,
            pin_d2: parse_optional_pin(vm, pins_id, "pin_d2")?,
            pin_d3: parse_optional_pin(vm, pins_id, "pin_d3")?,
            pin_d4: parse_optional_pin(vm, pins_id, "pin_d4")?,
            pin_d5: parse_optional_pin(vm, pins_id, "pin_d5")?,
            pin_d6: parse_optional_pin(vm, pins_id, "pin_d6")?,
            pin_d7: parse_optional_pin(vm, pins_id, "pin_d7")?,
            pin_vsync: parse_optional_pin(vm, pins_id, "pin_vsync")?,
            pin_href: parse_optional_pin(vm, pins_id, "pin_href")?,
            pin_pclk: parse_optional_pin(vm, pins_id, "pin_pclk")?,
        })
    } else {
        None
    };

    let options = platform::OpenOptions {
        pins,
        frame_size,
        pixel_format,
        jpeg_quality,
        fb_count,
        xclk_frequency,
        brightness,
        contrast,
        saturation,
        hmirror,
        vflip,
        width,
        height,
    };
    let config_value = make_config_value(vm, &options);
    Ok((options, config_value))
}

fn parse_configure_options(
    vm: &dyn BxVM,
    value: BxValue,
) -> Result<platform::ConfigureOptions, String> {
    let id = value
        .as_gc_id()
        .ok_or_else(|| "camera.configure() expects a settings struct".to_string())?;

    Ok(platform::ConfigureOptions {
        frame_size: if vm.struct_key_exists(id, "frameSize") {
            Some(normalize_frame_size(
                &vm.to_string(vm.struct_get(id, "frameSize")),
            ))
        } else {
            None
        },
        pixel_format: if vm.struct_key_exists(id, "pixelFormat") {
            Some(normalize_pixel_format(
                &vm.to_string(vm.struct_get(id, "pixelFormat")),
            ))
        } else {
            None
        },
        jpeg_quality: if vm.struct_key_exists(id, "jpegQuality") {
            Some(parse_i32(
                vm,
                vm.struct_get(id, "jpegQuality"),
                "jpegQuality",
            )?)
        } else {
            None
        },
        brightness: if vm.struct_key_exists(id, "brightness") {
            Some(parse_i32(
                vm,
                vm.struct_get(id, "brightness"),
                "brightness",
            )?)
        } else {
            None
        },
        contrast: if vm.struct_key_exists(id, "contrast") {
            Some(parse_i32(vm, vm.struct_get(id, "contrast"), "contrast")?)
        } else {
            None
        },
        saturation: if vm.struct_key_exists(id, "saturation") {
            Some(parse_i32(
                vm,
                vm.struct_get(id, "saturation"),
                "saturation",
            )?)
        } else {
            None
        },
        hmirror: if vm.struct_key_exists(id, "hmirror") {
            Some(vm.struct_get(id, "hmirror").as_bool())
        } else {
            None
        },
        vflip: if vm.struct_key_exists(id, "vflip") {
            Some(vm.struct_get(id, "vflip").as_bool())
        } else {
            None
        },
        width: parse_optional_u32_field(vm, id, "width")?,
        height: parse_optional_u32_field(vm, id, "height")?,
    })
}

fn apply_config_to_value(
    vm: &mut dyn BxVM,
    config: BxValue,
    settings: &platform::ConfigureOptions,
) -> Result<(), String> {
    let id = config
        .as_gc_id()
        .ok_or_else(|| "camera config is not a struct".to_string())?;
    if let Some(frame_size) = &settings.frame_size {
        let value = string_value(vm, frame_size.clone());
        vm.struct_set(id, "frameSize", value);
    }
    if let Some(pixel_format) = &settings.pixel_format {
        let value = string_value(vm, pixel_format.clone());
        vm.struct_set(id, "pixelFormat", value);
    }
    if let Some(jpeg_quality) = settings.jpeg_quality {
        vm.struct_set(id, "jpegQuality", BxValue::new_number(jpeg_quality as f64));
    }
    if let Some(brightness) = settings.brightness {
        vm.struct_set(id, "brightness", BxValue::new_number(brightness as f64));
    }
    if let Some(contrast) = settings.contrast {
        vm.struct_set(id, "contrast", BxValue::new_number(contrast as f64));
    }
    if let Some(saturation) = settings.saturation {
        vm.struct_set(id, "saturation", BxValue::new_number(saturation as f64));
    }
    if let Some(hmirror) = settings.hmirror {
        vm.struct_set(id, "hmirror", BxValue::new_bool(hmirror));
    }
    if let Some(vflip) = settings.vflip {
        vm.struct_set(id, "vflip", BxValue::new_bool(vflip));
    }
    if let Some(width) = settings.width {
        vm.struct_set(id, "width", BxValue::new_number(width as f64));
    }
    if let Some(height) = settings.height {
        vm.struct_set(id, "height", BxValue::new_number(height as f64));
    }
    Ok(())
}

fn create_camera_value(
    vm: &mut dyn BxVM,
    backend: platform::CameraHandle,
    config: BxValue,
) -> BxValue {
    let object = CameraObject {
        backend,
        config,
        closed: false,
    };
    BxValue::new_ptr(vm.native_object_new(Rc::new(RefCell::new(object))))
}

fn create_capture_result_value(vm: &mut dyn BxVM, capture: platform::CaptureData) -> BxValue {
    let bytes = BxValue::new_ptr(vm.bytes_new(capture.bytes));
    let format = string_value(vm, capture.format);
    let width = BxValue::new_number(capture.width as f64);
    let height = BxValue::new_number(capture.height as f64);
    let length = BxValue::new_number(vm.to_bytes(bytes).map(|b| b.len()).unwrap_or(0) as f64);
    let object = CaptureResultObject {
        bytes,
        format,
        width,
        height,
        length,
    };
    BxValue::new_ptr(vm.native_object_new(Rc::new(RefCell::new(object))))
}

fn write_capture_to_output(vm: &mut dyn BxVM, capture: platform::CaptureData) {
    vm.write_output("BX_CAMERA_BASE64_BEGIN\n");
    vm.write_output(&format!("format:{}\n", capture.format));
    vm.write_output(&format!("width:{}\n", capture.width));
    vm.write_output(&format!("height:{}\n", capture.height));
    vm.write_output(&format!("length:{}\n", capture.bytes.len()));

    let encoded = base64::engine::general_purpose::STANDARD.encode(&capture.bytes);
    for chunk in encoded.as_bytes().chunks(512) {
        if let Ok(text) = std::str::from_utf8(chunk) {
            vm.write_output(text);
            vm.write_output("\n");
        }
    }

    vm.write_output("BX_CAMERA_BASE64_END\n");
}

fn open_camera(vm: &mut dyn BxVM, args: &[BxValue]) -> Result<BxValue, String> {
    if args.is_empty() {
        let error = make_camera_error(
            vm,
            "invalidConfig",
            "camera.open() expects a config struct",
            None,
        );
        return rejected_future(vm, error);
    }

    let (options, config_value) = match parse_open_options(vm, args[0]) {
        Ok(parsed) => parsed,
        Err(message) => {
            let error = make_camera_error(vm, "invalidConfig", message, None);
            return rejected_future(vm, error);
        }
    };

    #[cfg(target_arch = "wasm32")]
    {
        return wasm_future_from_async(
            vm,
            async move { platform::open(&options).await },
            move |vm, backend| Ok(create_camera_value(vm, backend, config_value)),
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        future_from_result(
            vm,
            platform::open(&options),
            "openFailed",
            move |vm, backend| Ok(create_camera_value(vm, backend, config_value)),
        )
    }
}

#[bx_methods]
impl CameraObject {
    pub fn capture(&mut self, vm: &mut dyn BxVM) -> Result<BxValue, String> {
        if self.closed {
            let error = make_camera_error(vm, "cameraClosed", "camera is closed", None);
            return rejected_future(vm, error);
        }

        #[cfg(target_arch = "wasm32")]
        {
            let mut backend = self.backend.clone();
            return wasm_future_from_async(
                vm,
                async move { platform::capture(&mut backend).await },
                |vm, capture| Ok(create_capture_result_value(vm, capture)),
            );
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            return future_from_result(
                vm,
                platform::capture(&mut self.backend),
                "captureFailed",
                |vm, capture| Ok(create_capture_result_value(vm, capture)),
            );
        }
    }

    pub fn configure(&mut self, vm: &mut dyn BxVM, settings: BxValue) -> Result<BxValue, String> {
        if self.closed {
            let error = make_camera_error(vm, "cameraClosed", "camera is closed", None);
            return rejected_future(vm, error);
        }

        let parsed = match parse_configure_options(vm, settings) {
            Ok(parsed) => parsed,
            Err(message) => {
                let error = make_camera_error(vm, "invalidConfig", message, None);
                return rejected_future(vm, error);
            }
        };

        {
            match platform::configure(&mut self.backend, &parsed) {
                Ok(()) => {
                    apply_config_to_value(vm, self.config, &parsed)?;
                    resolved_future(vm, BxValue::new_null())
                }
                Err(message) => {
                    let error = make_camera_error(vm, "configureFailed", message, None);
                    rejected_future(vm, error)
                }
            }
        }
    }

    pub fn captureToSerial(&mut self, vm: &mut dyn BxVM) -> Result<BxValue, String> {
        if self.closed {
            let error = make_camera_error(vm, "cameraClosed", "camera is closed", None);
            return rejected_future(vm, error);
        }

        #[cfg(target_arch = "wasm32")]
        {
            let error = make_camera_error(
                vm,
                "notSupported",
                "captureToSerial() is only supported on native serial debugging targets",
                None,
            );
            return rejected_future(vm, error);
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            return future_from_result(
                vm,
                platform::capture(&mut self.backend),
                "captureFailed",
                |vm, capture| {
                    write_capture_to_output(vm, capture);
                    Ok(BxValue::new_null())
                },
            );
        }
    }

    pub fn close(&mut self, vm: &mut dyn BxVM) -> Result<BxValue, String> {
        if self.closed {
            return resolved_future(vm, BxValue::new_null());
        }

        {
            match platform::close(&mut self.backend) {
                Ok(()) => {
                    self.closed = true;
                    resolved_future(vm, BxValue::new_null())
                }
                Err(message) => {
                    let error = make_camera_error(vm, "closeFailed", message, None);
                    rejected_future(vm, error)
                }
            }
        }
    }

    pub fn getConfig(&mut self, vm: &mut dyn BxVM) -> Result<BxValue, String> {
        let _ = vm;
        Ok(self.config)
    }
}

impl BxNativeObject for CameraObject {
    fn get_property(&self, _name: &str) -> BxValue {
        BxValue::new_null()
    }

    fn set_property(&mut self, _name: &str, _value: BxValue) {}

    fn call_method(
        &mut self,
        vm: &mut dyn BxVM,
        id: usize,
        name: &str,
        args: &[BxValue],
    ) -> Result<BxValue, String> {
        self.dispatch_method(vm, id, name, args)
    }

    fn trace(&self, tracer: &mut dyn Tracer) {
        tracer.mark(&self.config);
    }
}

impl BxNativeObject for CaptureResultObject {
    fn get_property(&self, name: &str) -> BxValue {
        get_object_property(
            name,
            &[
                ("bytes", self.bytes),
                ("format", self.format),
                ("width", self.width),
                ("height", self.height),
                ("length", self.length),
            ],
        )
    }

    fn set_property(&mut self, _name: &str, _value: BxValue) {}

    fn call_method(
        &mut self,
        _vm: &mut dyn BxVM,
        _id: usize,
        name: &str,
        _args: &[BxValue],
    ) -> Result<BxValue, String> {
        Err(format!("Method {} not found", name))
    }

    fn trace(&self, tracer: &mut dyn Tracer) {
        tracer.mark(&self.bytes);
        tracer.mark(&self.format);
        tracer.mark(&self.width);
        tracer.mark(&self.height);
        tracer.mark(&self.length);
    }
}

impl BxNativeObject for CameraError {
    fn get_property(&self, name: &str) -> BxValue {
        get_object_property(
            name,
            &[
                ("code", self.code),
                ("message", self.message),
                ("details", self.details),
            ],
        )
    }

    fn set_property(&mut self, _name: &str, _value: BxValue) {}

    fn call_method(
        &mut self,
        _vm: &mut dyn BxVM,
        _id: usize,
        name: &str,
        _args: &[BxValue],
    ) -> Result<BxValue, String> {
        Err(format!("Method {} not found", name))
    }

    fn trace(&self, tracer: &mut dyn Tracer) {
        tracer.mark(&self.code);
        tracer.mark(&self.message);
        tracer.mark(&self.details);
    }
}

pub fn register_bifs() -> HashMap<String, BxNativeFunction> {
    let mut map = HashMap::new();
    map.insert("open".to_string(), open_camera as BxNativeFunction);
    map.insert("cameraopen".to_string(), open_camera as BxNativeFunction);
    map
}

pub fn register_classes() -> HashMap<String, BxNativeFunction> {
    HashMap::new()
}
