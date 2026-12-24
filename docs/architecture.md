# Architecture

Raven Translate is organized as a Cargo workspace. Each crate owns one responsibility and exposes a small API to the rest of the project.

## Data flow

The currently implemented recognition path is:

1. `raven-core` calls the capture API.
2. `raven-capture` starts `slurp` to obtain the selected rectangle.
3. `raven-capture` passes that geometry to `grim`, requesting PNG output on standard output.
4. The PNG bytes are validated and retained in memory as `CapturedImage`.
5. `raven-core` passes those bytes to `raven-ocr`.
6. `raven-ocr` sends the bytes to Tesseract through stdin and returns recognized text.
7. `raven-core` retains the original slurp geometry alongside the OCR and translation result.
8. `raven-overlay` passes the translated text to YAD and positions an always-on-top window below the selected region.

No shell is used for the capture commands, and the screen capture pipeline does not create a temporary image file.

## Crate responsibilities

### `raven-capture`

- Owns `CaptureConfig`, `CapturedImage`, and `CaptureError`.
- Keeps the selected slurp geometry available through `CapturedImage::geometry`.
- Provides `capture_region` and `capture_region_with_config`.
- Uses `slurp` for interactive geometry selection and `grim` for PNG capture.
- Allows custom executable paths, which also makes command behavior testable with mock executables.

### `raven-ocr`

- Owns OCR language, page-segmentation, configuration, and error types.
- Supports image-path OCR and in-memory image OCR.
- Uses Tesseract's `stdin` input mode for encoded image bytes.
- Supports English (`eng`) and Persian (`fas`) language identifiers in the current API.
- Image preprocessing is optional; the default OCR options do not enable it.

### `raven-core`

- Provides the higher-level recognition API.
- Exposes `recognize_image`, `recognize_image_with_options`, `recognize_region`, `recognize_region_with_mode`, and `recognize_region_with_config`.
- Provides `translate_region` and `translate_region_with_config` for the complete capture → OCR → translation flow.
- Returns `region_geometry` with the recognized and translated text so presentation layers can position an overlay.
- Wraps capture, OCR, and translation failures in `CoreError`.

### `raven-translation`

- Defines `Language`, `TranslationRequest`, `TranslationResponse`, `TranslationError`, and the `TranslationEngine` trait.
- Provides an offline Argos Translate engine through a small Python JSON bridge.
- Provides a LibreTranslate-compatible HTTP engine.
- Keeps backend-specific details behind the common engine interface.

### `raven-overlay`

- Displays translated text through the external YAD utility.
- Places the window below the selected region using the geometry returned by `raven-core`.
- Supports custom YAD executable paths, window dimensions, timeout, and vertical offset.
- Does not add a GUI toolkit dependency to the Rust workspace.

### `raven-settings`

The settings crate remains a placeholder for future application configuration.

## Workspace structure

```text
raven-translate/
├── .github/workflows/ci.yml
├── crates/
│   ├── capture/
│   ├── core/
│   ├── ocr/
│   ├── overlay/
│   ├── settings/
│   └── translation/
│       ├── python/argos_bridge.py
│       └── tests/
├── Cargo.toml
└── Cargo.lock
```

## Design constraints

- Keep external command execution explicit and avoid shell interpolation.
- Prefer in-memory image transfer between capture and OCR.
- Keep backend-specific translation behavior behind `TranslationEngine`.
- Make tests independent from a desktop session and heavyweight external models whenever practical.
