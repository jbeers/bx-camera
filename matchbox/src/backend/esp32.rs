use esp_idf_sys::{self, camera};

#[derive(Clone, Debug)]
pub struct CameraHandle {
    width_hint: u32,
    height_hint: u32,
}

#[derive(Clone, Debug)]
pub struct CameraPins {
    pub pin_pwdn: i32,
    pub pin_reset: i32,
    pub pin_xclk: i32,
    pub pin_siod: i32,
    pub pin_sioc: i32,
    pub pin_d0: i32,
    pub pin_d1: i32,
    pub pin_d2: i32,
    pub pin_d3: i32,
    pub pin_d4: i32,
    pub pin_d5: i32,
    pub pin_d6: i32,
    pub pin_d7: i32,
    pub pin_vsync: i32,
    pub pin_href: i32,
    pub pin_pclk: i32,
}

#[derive(Clone, Debug)]
pub struct OpenOptions {
    pub pins: Option<CameraPins>,
    pub frame_size: String,
    pub pixel_format: String,
    pub jpeg_quality: i32,
    pub fb_count: i32,
    pub xclk_frequency: u32,
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub hmirror: bool,
    pub vflip: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct ConfigureOptions {
    pub frame_size: Option<String>,
    pub pixel_format: Option<String>,
    pub jpeg_quality: Option<i32>,
    pub brightness: Option<i32>,
    pub contrast: Option<i32>,
    pub saturation: Option<i32>,
    pub hmirror: Option<bool>,
    pub vflip: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct CaptureData {
    pub bytes: Vec<u8>,
    pub format: String,
    pub width: u32,
    pub height: u32,
}

fn esp_ok(code: i32, action: &str) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("{} failed with esp_err_t={}", action, code))
    }
}

fn parse_frame_size(input: &str) -> Result<camera::framesize_t, String> {
    let normalized = input.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "qqvga" => Ok(camera::framesize_t_FRAMESIZE_QQVGA),
        "hqvga" => Ok(camera::framesize_t_FRAMESIZE_HQVGA),
        "qvga" => Ok(camera::framesize_t_FRAMESIZE_QVGA),
        "cif" => Ok(camera::framesize_t_FRAMESIZE_CIF),
        "vga" => Ok(camera::framesize_t_FRAMESIZE_VGA),
        "svga" => Ok(camera::framesize_t_FRAMESIZE_SVGA),
        "xga" => Ok(camera::framesize_t_FRAMESIZE_XGA),
        "hd" => Ok(camera::framesize_t_FRAMESIZE_HD),
        "sxga" => Ok(camera::framesize_t_FRAMESIZE_SXGA),
        "uxga" => Ok(camera::framesize_t_FRAMESIZE_UXGA),
        _ => Err(format!("Unsupported frameSize '{}'", input)),
    }
}

fn frame_size_dimensions(input: &str) -> (u32, u32) {
    match input.trim().to_ascii_lowercase().as_str() {
        "qqvga" => (160, 120),
        "hqvga" => (240, 176),
        "qvga" => (320, 240),
        "cif" => (400, 296),
        "vga" => (640, 480),
        "svga" => (800, 600),
        "xga" => (1024, 768),
        "hd" => (1280, 720),
        "sxga" => (1280, 1024),
        "uxga" => (1600, 1200),
        _ => (0, 0),
    }
}

fn parse_pixel_format(input: &str) -> Result<camera::pixformat_t, String> {
    if input.eq_ignore_ascii_case("jpeg") {
        Ok(camera::pixformat_t_PIXFORMAT_JPEG)
    } else {
        Err(format!(
            "Unsupported pixelFormat '{}'; ESP32 v1 supports jpeg only",
            input
        ))
    }
}

unsafe fn sensor_ptr() -> Result<*mut camera::sensor_t, String> {
    let ptr = camera::esp_camera_sensor_get();
    if ptr.is_null() {
        Err("esp_camera_sensor_get() returned null".to_string())
    } else {
        Ok(ptr)
    }
}

unsafe fn apply_sensor_settings(
    sensor: *mut camera::sensor_t,
    options: &ConfigureOptions,
) -> Result<(), String> {
    if let Some(frame_size) = &options.frame_size {
        let frame_size = parse_frame_size(frame_size)?;
        let set_framesize = (*sensor)
            .set_framesize
            .ok_or_else(|| "sensor.set_framesize is unavailable".to_string())?;
        esp_ok(set_framesize(sensor, frame_size), "sensor.set_framesize")?;
    }

    if let Some(pixel_format) = &options.pixel_format {
        let pixel_format = parse_pixel_format(pixel_format)?;
        let set_pixformat = (*sensor)
            .set_pixformat
            .ok_or_else(|| "sensor.set_pixformat is unavailable".to_string())?;
        esp_ok(set_pixformat(sensor, pixel_format), "sensor.set_pixformat")?;
    }

    if let Some(jpeg_quality) = options.jpeg_quality {
        let set_quality = (*sensor)
            .set_quality
            .ok_or_else(|| "sensor.set_quality is unavailable".to_string())?;
        esp_ok(set_quality(sensor, jpeg_quality), "sensor.set_quality")?;
    }

    if let Some(brightness) = options.brightness {
        let set_brightness = (*sensor)
            .set_brightness
            .ok_or_else(|| "sensor.set_brightness is unavailable".to_string())?;
        esp_ok(set_brightness(sensor, brightness), "sensor.set_brightness")?;
    }

    if let Some(contrast) = options.contrast {
        let set_contrast = (*sensor)
            .set_contrast
            .ok_or_else(|| "sensor.set_contrast is unavailable".to_string())?;
        esp_ok(set_contrast(sensor, contrast), "sensor.set_contrast")?;
    }

    if let Some(saturation) = options.saturation {
        let set_saturation = (*sensor)
            .set_saturation
            .ok_or_else(|| "sensor.set_saturation is unavailable".to_string())?;
        esp_ok(set_saturation(sensor, saturation), "sensor.set_saturation")?;
    }

    if let Some(hmirror) = options.hmirror {
        let set_hmirror = (*sensor)
            .set_hmirror
            .ok_or_else(|| "sensor.set_hmirror is unavailable".to_string())?;
        esp_ok(
            set_hmirror(sensor, if hmirror { 1 } else { 0 }),
            "sensor.set_hmirror",
        )?;
    }

    if let Some(vflip) = options.vflip {
        let set_vflip = (*sensor)
            .set_vflip
            .ok_or_else(|| "sensor.set_vflip is unavailable".to_string())?;
        esp_ok(
            set_vflip(sensor, if vflip { 1 } else { 0 }),
            "sensor.set_vflip",
        )?;
    }

    Ok(())
}

pub fn open(options: &OpenOptions) -> Result<CameraHandle, String> {
    let pins = options
        .pins
        .as_ref()
        .ok_or_else(|| "ESP32 camera.open() requires a pins struct".to_string())?;

    let frame_size = parse_frame_size(&options.frame_size)?;
    let pixel_format = parse_pixel_format(&options.pixel_format)?;

    let mut config: camera::camera_config_t = unsafe { std::mem::zeroed() };
    config.pin_pwdn = pins.pin_pwdn;
    config.pin_reset = pins.pin_reset;
    config.pin_xclk = pins.pin_xclk;
    config.__bindgen_anon_1.pin_sccb_sda = pins.pin_siod;
    config.__bindgen_anon_2.pin_sccb_scl = pins.pin_sioc;
    config.pin_d0 = pins.pin_d0;
    config.pin_d1 = pins.pin_d1;
    config.pin_d2 = pins.pin_d2;
    config.pin_d3 = pins.pin_d3;
    config.pin_d4 = pins.pin_d4;
    config.pin_d5 = pins.pin_d5;
    config.pin_d6 = pins.pin_d6;
    config.pin_d7 = pins.pin_d7;
    config.pin_vsync = pins.pin_vsync;
    config.pin_href = pins.pin_href;
    config.pin_pclk = pins.pin_pclk;
    config.xclk_freq_hz = options.xclk_frequency as i32;
    config.ledc_timer = camera::ledc_timer_t_LEDC_TIMER_0;
    config.ledc_channel = camera::ledc_channel_t_LEDC_CHANNEL_0;
    config.pixel_format = pixel_format;
    config.frame_size = frame_size;
    config.jpeg_quality = options.jpeg_quality;
    config.fb_count = options.fb_count.max(1) as usize;
    config.grab_mode = camera::camera_grab_mode_t_CAMERA_GRAB_WHEN_EMPTY;
    config.fb_location = camera::camera_fb_location_t_CAMERA_FB_IN_DRAM;

    unsafe {
        esp_idf_sys::link_patches();
        esp_ok(camera::esp_camera_init(&config), "esp_camera_init")?;
        let sensor = sensor_ptr()?;
        let configure = ConfigureOptions {
            frame_size: Some(options.frame_size.clone()),
            pixel_format: Some(options.pixel_format.clone()),
            jpeg_quality: Some(options.jpeg_quality),
            brightness: Some(options.brightness),
            contrast: Some(options.contrast),
            saturation: Some(options.saturation),
            hmirror: Some(options.hmirror),
            vflip: Some(options.vflip),
            width: options.width,
            height: options.height,
        };
        apply_sensor_settings(sensor, &configure)?;
    }

    let (mut width_hint, mut height_hint) = frame_size_dimensions(&options.frame_size);
    if let Some(width) = options.width {
        width_hint = width;
    }
    if let Some(height) = options.height {
        height_hint = height;
    }

    Ok(CameraHandle {
        width_hint,
        height_hint,
    })
}

pub fn configure(handle: &mut CameraHandle, options: &ConfigureOptions) -> Result<(), String> {
    unsafe {
        let sensor = sensor_ptr()?;
        apply_sensor_settings(sensor, options)?;
    }

    if let Some(frame_size) = &options.frame_size {
        let (width, height) = frame_size_dimensions(frame_size);
        if width > 0 && height > 0 {
            handle.width_hint = width;
            handle.height_hint = height;
        }
    }
    if let Some(width) = options.width {
        handle.width_hint = width;
    }
    if let Some(height) = options.height {
        handle.height_hint = height;
    }

    Ok(())
}

pub fn capture(handle: &mut CameraHandle) -> Result<CaptureData, String> {
    unsafe {
        let frame = camera::esp_camera_fb_get();
        if frame.is_null() {
            return Err("esp_camera_fb_get() returned null".to_string());
        }

        let bytes = std::slice::from_raw_parts((*frame).buf, (*frame).len as usize).to_vec();
        let width = if (*frame).width > 0 {
            (*frame).width as u32
        } else {
            handle.width_hint
        };
        let height = if (*frame).height > 0 {
            (*frame).height as u32
        } else {
            handle.height_hint
        };

        camera::esp_camera_fb_return(frame);

        Ok(CaptureData {
            bytes,
            format: "jpeg".to_string(),
            width,
            height,
        })
    }
}

pub fn close(_handle: &mut CameraHandle) -> Result<(), String> {
    unsafe { esp_ok(camera::esp_camera_deinit(), "esp_camera_deinit") }
}
