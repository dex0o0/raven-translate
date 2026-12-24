# Architecture

Raven Translate is organized as a Cargo workspace. Each crate owns one responsibility and exposes a small API to the rest of the project.

## Data flow

The currently implemented application path is:

1. `raven-app` loads `AppSettings`, applies environment and command-line overrides, and selects a translation backend.
2. `raven-core` calls the capture API.
3. `raven-capture` starts `slurp` to obtain the selected rectangle.
4. `raven-capture` passes that geometry to `grim`, requesting PNG output on standard output.
5. The PNG bytes are validated and retained in memory as `CapturedImage`.
6. `raven-core` passes those bytes to `raven-ocr`.
7. `raven-ocr` sends the bytes to Tesseract through stdin and returns recognized text.
8. `raven-core` sends the recognized text to the selected `raven-translation` engine and retains the region geometry.
9. `raven-app` prints the recognized and translated text and optionally invokes `raven-overlay`.
10. `raven-overlay` passes the translated text to YAD and positions an always-on-top window below the selected screen region.

The separate `raven-config` binary presents the shared settings in a styled
GTK4 notebook with Translation, OCR, Backend, and Overlay tabs, then saves them
with `raven-settings`. Language choices are non-editable name/code dropdowns;
OCR languages are independent toggles. Argos execution paths and the
LibreTranslate endpoint are grouped in the Backend tab. Because YAD embeds tab
processes with GTK's X11-only `GtkPlug`/`GtkSocket` widgets, the notebook and
plug processes select the X11 backend (XWayland on Wayland sessions). The main
`raven` binary reads those same preferences on its next run.

No shell is used for the capture commands, and the screen capture pipeline does not create a temporary image file. The CLI materializes the embedded Argos bridge script in the system temporary directory only when Argos is selected and no custom bridge path is configured.

## Crate responsibilities

### `raven-app`

- Provides the runnable `raven` and `raven-config` binaries.
- The `raven` binary loads persistent preferences from `raven-settings` and applies environment/CLI overrides.
- The `raven-config` binary provides a compact, four-tab YAD notebook with language dropdowns, OCR toggles, backend settings, and overlay preferences. Its notebook and tab plug processes use the GTK X11 backend so the XEmbed-based tabs work through XWayland on Wayland sessions.
- Parses source/target languages, OCR languages, OCR mode, engine selection, and backend configuration.
- Saves effective non-secret CLI preferences when `--save-settings` is requested.
- Creates the selected translation engine and calls the core pipeline.
- Prints recognized and translated text, then optionally displays the overlay.
- Keeps API keys in environment variables rather than command-line arguments or the settings file.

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

- Provides the higher-level recognition and translation APIs.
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

- Defines the shared `AppSettings` model for translation, OCR, backend paths,
  LibreTranslate endpoint, and overlay preferences.
- Loads and saves JSON under the user's XDG configuration directory, falling
  back to `~/.config/raven-translate/settings.json`.
- Creates parent directories and writes settings through a temporary file
  followed by an atomic rename.
- Does not store API keys; secrets remain in environment variables.
- The CLI loads these preferences at startup; the `raven-config` editor updates
  the same file.

## Workspace structure

```text
raven-translate/
├── .github/workflows/ci.yml
├── crates/
│   ├── app/
│   │   └── src/
│   │       ├── main.rs
│   │       └── settings_ui.rs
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
- Keep the app entry point thin: business logic remains in the domain crates.
