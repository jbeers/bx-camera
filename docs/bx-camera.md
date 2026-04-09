# `bx-camera`

## Overview

`bx-camera` is a Matchbox-compatible BoxLang module for still-image camera capture.

Current targets:

| Environment | Backend | Status |
|---|---|---|
| Browser / WASM | `getUserMedia()` + canvas JPEG capture | implemented |
| ESP32-S3 / ESP-IDF | `espressif/esp32-camera` | implemented |
| Native host | stub / unsupported | placeholder |

The module is intentionally camera-focused:

- explicit camera construction with a config struct
- JPEG-first still capture
- mutable runtime settings
- binary image bytes returned as Matchbox bytes

Out of scope for v1:

- filesystem / SD card writes
- flash / torch control
- video streaming
- non-JPEG formats as a portability guarantee

## Stable Core

The stable cross-target contract is intentionally small:

- `cameraOpen(config)`
- `camera.capture()`
- `camera.close()`
- `CaptureResult { bytes, format, width, height, length }`

That small surface is where combining ESP32 and browser/WASM support makes sense.
Everything else should be treated as target-specific unless documented otherwise.

## Public API

```boxlang
cam = cameraOpen({
    "pins": {
        "pin_pwdn": null,
        "pin_reset": null,
        "pin_xclk": 10,
        "pin_siod": 40,
        "pin_sioc": 39,
        "pin_d0": 15,
        "pin_d1": 17,
        "pin_d2": 18,
        "pin_d3": 16,
        "pin_d4": 14,
        "pin_d5": 12,
        "pin_d6": 11,
        "pin_d7": 48,
        "pin_vsync": 38,
        "pin_href": 47,
        "pin_pclk": 13
    },
    "frameSize": "svga",
    "pixelFormat": "jpeg",
    "jpegQuality": 12
}).get()

capture = cam.capture().get()
println(capture.format, capture.width, capture.height, bytesLen(capture.bytes))
```

### Module-level

```boxlang
cameraOpen(config) -> Future<Camera>
```

### `Camera`

```boxlang
camera.capture() -> Future<CaptureResult>
camera.configure(settings) -> Future<void>
camera.close() -> Future<void>
camera.getConfig() -> struct
```

ESP32-only debug helper:

```boxlang
camera.captureToSerial() -> Future<void>
```

`captureToSerial()` is not part of the portable core API. It exists only as a low-memory debugging/export path for serial-connected ESP32 targets.

### `CaptureResult`

Properties:

- `bytes`
- `format`
- `width`
- `height`
- `length`

### `CameraError`

Properties:

- `code`
- `message`
- `details`

## Config

Open-time config fields:

- `pins`
- `frameSize`
- `pixelFormat`
- `jpegQuality`
- `fbCount`
- `xclkFrequency`
- `brightness`
- `contrast`
- `saturation`
- `hmirror`
- `vflip`
- `width`
- `height`

Mutable settings in `configure()`:

- `frameSize`
- `pixelFormat`
- `jpegQuality`
- `brightness`
- `contrast`
- `saturation`
- `hmirror`
- `vflip`
- `width`
- `height`

Notes:

- `pins` is required for ESP32 targets and ignored for browser/WASM targets.
- `pixelFormat` is `jpeg` only in v1.
- Browser/WASM applies `width`, `height`, and JPEG export quality directly. Other image tuning keys are accepted for API parity but browser behavior may not match ESP32 sensor control.
- ESP32 examples currently target the Seeed XIAO ESP32S3 Sense camera wiring.
- Avoid helper functions with default parameters in critical Matchbox scripts for now; a runtime/local-binding bug was observed during `bx-camera` smoke testing.
