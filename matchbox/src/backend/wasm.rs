use base64::Engine;
use js_sys::Reflect;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlVideoElement, MediaStream,
    MediaStreamConstraints, MediaTrackConstraints, Window,
};

#[derive(Clone, Debug)]
pub struct CameraHandle {
    stream: MediaStream,
    video: HtmlVideoElement,
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    jpeg_quality: f64,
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

fn window() -> Result<Window, String> {
    web_sys::window().ok_or_else(|| "window is unavailable".to_string())
}

fn frame_size_dimensions(input: &str) -> Option<(u32, u32)> {
    match input.trim().to_ascii_lowercase().as_str() {
        "qqvga" => Some((160, 120)),
        "qvga" => Some((320, 240)),
        "vga" => Some((640, 480)),
        "svga" => Some((800, 600)),
        "xga" => Some((1024, 768)),
        "hd" => Some((1280, 720)),
        _ => None,
    }
}

fn encoder_quality(value: i32) -> f64 {
    let inverted = 63_i32.saturating_sub(value.clamp(0, 63));
    (inverted as f64 / 63.0).clamp(0.05, 1.0)
}

fn stop_stream(stream: &MediaStream) {
    let tracks = stream.get_tracks();
    for idx in 0..tracks.length() {
        let track = tracks.get(idx);
        if let Ok(stop) = Reflect::get(&track, &JsValue::from_str("stop")) {
            if let Some(stop_fn) = stop.dyn_ref::<js_sys::Function>() {
                let _ = stop_fn.call0(&track);
            }
        }
    }
}

pub async fn open(options: &OpenOptions) -> Result<CameraHandle, String> {
    if !options.pixel_format.eq_ignore_ascii_case("jpeg") {
        return Err("Browser camera v1 supports jpeg only".to_string());
    }

    let window = window()?;
    let document = window
        .document()
        .ok_or_else(|| "document is unavailable".to_string())?;
    let media_devices = window
        .navigator()
        .media_devices()
        .map_err(|error| format!("navigator.mediaDevices unavailable: {:?}", error))?;

    let constraints = MediaStreamConstraints::new();
    let video_constraints = MediaTrackConstraints::new();
    let (default_width, default_height) =
        frame_size_dimensions(&options.frame_size).unwrap_or((640, 480));
    video_constraints.set_width(&JsValue::from_f64(
        options.width.unwrap_or(default_width) as f64
    ));
    video_constraints.set_height(&JsValue::from_f64(
        options.height.unwrap_or(default_height) as f64
    ));
    constraints.set_video(&JsValue::from(video_constraints));

    let stream_value = JsFuture::from(
        media_devices
            .get_user_media_with_constraints(&constraints)
            .map_err(|error| format!("getUserMedia() failed to start: {:?}", error))?,
    )
    .await
    .map_err(|error| format!("getUserMedia() rejected: {:?}", error))?;
    let stream: MediaStream = stream_value
        .dyn_into()
        .map_err(|_| "getUserMedia() did not return a MediaStream".to_string())?;

    let video: HtmlVideoElement = document
        .create_element("video")
        .map_err(|error| format!("failed to create <video>: {:?}", error))?
        .dyn_into()
        .map_err(|_| "created element is not an HtmlVideoElement".to_string())?;
    video.set_autoplay(true);
    video.set_muted(true);
    video.set_src_object(Some(&stream));
    let _ = JsFuture::from(
        video
            .play()
            .map_err(|error| format!("video.play() failed: {:?}", error))?,
    )
    .await
    .map_err(|error| format!("video.play() rejected: {:?}", error))?;

    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(|error| format!("failed to create <canvas>: {:?}", error))?
        .dyn_into()
        .map_err(|_| "created element is not an HtmlCanvasElement".to_string())?;
    let context: CanvasRenderingContext2d = canvas
        .get_context("2d")
        .map_err(|error| format!("failed to get canvas context: {:?}", error))?
        .ok_or_else(|| "2D canvas context is unavailable".to_string())?
        .dyn_into()
        .map_err(|_| "canvas context is not 2D".to_string())?;

    Ok(CameraHandle {
        stream,
        video,
        canvas,
        context,
        jpeg_quality: encoder_quality(options.jpeg_quality),
        width_hint: options.width.unwrap_or(default_width),
        height_hint: options.height.unwrap_or(default_height),
    })
}

pub fn configure(handle: &mut CameraHandle, options: &ConfigureOptions) -> Result<(), String> {
    if let Some(pixel_format) = &options.pixel_format {
        if !pixel_format.eq_ignore_ascii_case("jpeg") {
            return Err("Browser camera v1 supports jpeg only".to_string());
        }
    }

    if let Some(jpeg_quality) = options.jpeg_quality {
        handle.jpeg_quality = encoder_quality(jpeg_quality);
    }
    if let Some(frame_size) = &options.frame_size {
        if let Some((width, height)) = frame_size_dimensions(frame_size) {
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

pub async fn capture(handle: &mut CameraHandle) -> Result<CaptureData, String> {
    let width = handle.video.video_width().max(handle.width_hint);
    let height = handle.video.video_height().max(handle.height_hint);
    if width == 0 || height == 0 {
        return Err("camera stream is not ready yet".to_string());
    }

    handle.canvas.set_width(width);
    handle.canvas.set_height(height);
    handle
        .context
        .draw_image_with_html_video_element(&handle.video, 0.0, 0.0)
        .map_err(|error| format!("drawing video frame failed: {:?}", error))?;

    let data_url = handle
        .canvas
        .to_data_url_with_type_and_encoder_options(
            "image/jpeg",
            &JsValue::from_f64(handle.jpeg_quality),
        )
        .map_err(|error| format!("canvas export failed: {:?}", error))?;
    let encoded = data_url
        .split_once(',')
        .ok_or_else(|| "camera capture did not return a data URL".to_string())?
        .1;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| format!("failed to decode JPEG payload: {}", error))?;

    Ok(CaptureData {
        bytes,
        format: "jpeg".to_string(),
        width,
        height,
    })
}

pub fn close(handle: &mut CameraHandle) -> Result<(), String> {
    stop_stream(&handle.stream);
    handle.video.set_src_object(None);
    Ok(())
}
