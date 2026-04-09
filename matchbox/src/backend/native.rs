#[derive(Clone, Debug)]
pub struct CameraHandle;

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

pub fn open(_options: &OpenOptions) -> Result<CameraHandle, String> {
    Err("camera.open() is only supported on ESP32 and browser WASM targets".to_string())
}

pub fn configure(_handle: &mut CameraHandle, _options: &ConfigureOptions) -> Result<(), String> {
    Err("camera.configure() is only supported on ESP32 and browser WASM targets".to_string())
}

pub fn capture(_handle: &mut CameraHandle) -> Result<CaptureData, String> {
    Err("camera.capture() is only supported on ESP32 and browser WASM targets".to_string())
}

pub fn close(_handle: &mut CameraHandle) -> Result<(), String> {
    Ok(())
}
