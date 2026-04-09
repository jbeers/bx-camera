# bx-camera

`bx-camera` is a Matchbox-native BoxLang module for still-image camera capture.

Current targets:

- browser / WASM via `getUserMedia()`
- ESP32-S3 via ESP-IDF and `espressif/esp32-camera`

V1 is intentionally narrow:

- explicit camera construction with a config struct
- JPEG-first capture
- mutable runtime settings
- image bytes returned as Matchbox binary bytes

## Core Contract

The part of `bx-camera` that is worth sharing across ESP32 and browser/WASM is intentionally narrow:

- `cameraOpen(config)`
- `cam.capture()`
- `cam.close()`
- `CaptureResult { bytes, format, width, height, length }`

That is the stable surface to build your app around. Board pins, serial helpers, and lower-level sensor behavior are target-specific details around that core.

Out of scope in v1:

- filesystem / SD card writes
- flash / torch control
- streaming video
- cross-target guarantees for non-JPEG formats

## Status

The shared wrapper and both target backends are scaffolded.

- Host `cargo check` passes for the native crate
- `cargo check --target wasm32-unknown-unknown` passes
- ESP32 camera capture has been validated on a XIAO ESP32S3 Sense path with JPEG capture working
- Matchbox itself still has a known runtime bug around some default-parameter function cases

## Module Layout

```text
bx-camera/
├── ModuleConfig.bx
├── matchbox/
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       └── backend/
│           ├── esp32.rs
│           ├── native.rs
│           └── wasm.rs
├── docs/
│   └── bx-camera.md
└── examples/
    ├── esp32-capture-smoke.bxs
    └── wasm-capture-smoke.bxs
```

## API

The module currently exposes `cameraOpen(config)`, which returns a future that resolves to a `Camera`.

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
    "frameSize": "qvga",
    "pixelFormat": "jpeg",
    "jpegQuality": 12
}).get()

capture = cam.capture().get()
println(capture.format, capture.width, capture.height, bytesLen(capture.bytes))
cam.close().get()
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

This is a debug/export helper, not part of the portable app-facing core.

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

Runtime `configure()` fields:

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

- `pins` is required on ESP32 and ignored on browser/WASM.
- Pin fields are named and required, but `pin_pwdn` and `pin_reset` may be `null`.
- `pixelFormat` is `jpeg` only in v1.
- Browser/WASM uses `width`, `height`, and JPEG encoder quality directly. The other tuning fields are accepted for API alignment but are not currently mapped to browser camera controls.

### ESP32 Pins

The ESP32 config expects this shape:

```boxlang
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
}
```

These values reflect the currently working XIAO ESP32S3 Sense mapping used during smoke testing.

## Using The Module In An App

If you want another Matchbox app to consume this module locally, add it as a dependency in that app's `box.json`.

Example:

```json
{
  "dependencies": {
    "bx-camera": "../bx-camera"
  }
}
```

Matchbox will discover the module through the standard module resolution flow.

## Running The Examples

The examples in [`examples/`](/home/jacob/dev/jbeers/bx-camera/examples) assume you are running from this repository root.

### WASM Smoke Example

This example uses browser camera access through `getUserMedia()`.

Compile it with Matchbox:

```bash
matchbox examples/wasm-capture-smoke.bxs --target wasm
```

What to expect:

- the build should succeed on a machine with your Matchbox WASM toolchain installed
- the browser runtime will prompt for camera permission
- the script prints `format`, `width`, `height`, and `length`

Important:

- `--target wasm` produces a WASM artifact, not a full browser app shell
- you still need to load the generated output in a browser environment that provides camera access
- camera access normally requires a secure context such as `https://` or localhost

### ESP32 Smoke Example

This example initializes the ESP32 camera, captures a JPEG, prints metadata, prints the leading bytes, and then streams the full image over serial as base64 markers for host-side reconstruction.

Before building:

1. Activate your ESP-IDF environment.
2. Set the Rust ESP toolchain in the shell used for the build.
3. Update the pin map in [`examples/esp32-capture-smoke.bxs`](/home/jacob/dev/jbeers/bx-camera/examples/esp32-capture-smoke.bxs) to match your board.
4. Start with a small frame size such as `qvga` unless you have confirmed working PSRAM on the board.

Typical shell setup:

```bash
source /path/to/esp-idf/export.sh
export RUSTUP_TOOLCHAIN=esp
export ESP_IDF_ESPUP_CLANG_SYMLINK=ignore
export LIBCLANG_PATH=/usr/lib64
export PATH="$HOME/.cargo/bin:$PATH"
```

Build and flash:

```bash
matchbox examples/esp32-capture-smoke.bxs --target esp32 --chip esp32s3 --full-flash
```

What to expect:

- Matchbox should fuse the module into the ESP32 build
- the board should boot and run the script
- serial output should include `format`, `width`, `height`, `length`, a leading-byte preview, and `BX_CAMERA_BASE64_BEGIN` / `BX_CAMERA_BASE64_END` markers

Important:

- because this repo is itself a module, use `--module .` when running the examples directly from this repository

Example:

```bash
matchbox examples/esp32-capture-smoke.bxs --module . --target esp32 --chip esp32s3 --full-flash
```

### ESP32 App Example

If you want the app-facing path without the serial debug export, use:

```bash
matchbox examples/esp32-capture-for-app.bxs --module . --target esp32 --chip esp32s3 --full-flash
```

That example stops at `capture.bytes` and is the better starting point for application code.

## Known Issues

- Matchbox currently appears to have a runtime bug involving some helper functions that declare default parameters. This was isolated separately in [spec-misbind-local-error.md](/home/jacob/dev/jbeers/bx-camera/spec-misbind-local-error.md).
- `captureToSerial()` is ESP32-only and intended for debugging/export, not normal application flow.

If you only want to iterate on the firmware build flow, the Matchbox ESP32 docs also describe `--flash` and `--watch` modes.

## Verification

Local verification completed in this repo:

```bash
cd matchbox
cargo check
cargo check --target wasm32-unknown-unknown
```

These checks validate the Rust wrapper layer and WASM backend compilation. They do not prove the ESP32 target is fully correct on hardware yet.

## References

- Module docs: [docs/bx-camera.md](/home/jacob/dev/jbeers/bx-camera/docs/bx-camera.md)
- Matchbox module guide: `/home/jacob/dev/ortus-boxlang/matchbox/docs/rust-modules-guide.md`
- Matchbox ESP32 docs: `/home/jacob/dev/ortus-boxlang/matchbox/docs/building-and-deploying/esp32.md`
