# Architecture

Raven Translate is organized as a Cargo workspace. Each crate owns one responsibility and exposes a small API to the rest of the project.

## Data flow

The currently implemented application path is:

1. **raven-app** loads **AppSettings**, then applies environment and command-line overrides.
2. **raven-app** selects the configured translation backend.
3. **raven-core** calls the capture API.
4. **raven-capture** starts **slurp** to obtain the selected rectangle.
5. **raven-capture** passes that geometry to **grim**, requesting PNG output on standard output.
6. The PNG bytes are validated and retained in memory as **CapturedImage**.
7. **raven-core** passes those bytes to **raven-ocr**.
8. **raven-ocr** sends the bytes to Tesseract through stdin and returns recognized text.
9. **raven-core** sends the recognized text to the selected **raven-translation** engine and retains the selected region geometry.
10. **raven-app** prints the recognized and translated text and optionally invokes **raven-overlay**.
11. **raven-overlay** opens a native GTK4 window containing a scrollable translation view, Copy and Close actions, and an automatic timeout.

The separate **raven-config** binary edits the same **AppSettings** model in a native GTK4 window with **Translation**, **OCR**, **Backend**, and **Overlay** tabs. It saves preferences through **raven-settings**; the **raven-translate** CLI reads those preferences on its next run.

No shell is used for capture commands, and the screen capture pipeline does not create a temporary image file. When Argos is selected and no custom bridge path is configured, the CLI materializes the embedded Python bridge script in the system temporary directory.

## Crate responsibilities

### raven-app

- Provides the **raven-translate** CLI, the backwards-compatible **raven** alias, and the **raven-config** settings editor.
- Loads persistent preferences from **raven-settings** and applies environment and CLI overrides.
- Creates the selected translation engine and calls the core pipeline.
- Prints recognized and translated text, then optionally displays the overlay.
- Keeps API keys in environment variables rather than command-line arguments or the settings file.
- Provides a four-tab GTK4 settings window for translation, OCR, backend, and overlay preferences.

### raven-capture

- Owns **CaptureConfig**, **CapturedImage**, and **CaptureError**.
- Keeps the selected slurp geometry available through **CapturedImage::geometry**.
- Provides **capture_region** and **capture_region_with_config**.
- Uses **slurp** for interactive geometry selection and **grim** for PNG capture.
- Allows custom executable paths, which also makes command behavior testable with mock executables.

### raven-ocr

- Owns OCR language, page-segmentation, configuration, and error types.
- Supports image-path OCR and in-memory image OCR.
- Uses Tesseract's stdin input mode for encoded image bytes.
- Supports English (**eng**) and Persian (**fas**) language identifiers in the current API.
- Keeps image preprocessing optional; default OCR options do not enable it.

### raven-core

- Provides the higher-level recognition and translation APIs.
- Exposes **recognize_image**, **recognize_image_with_options**, **recognize_region**, **recognize_region_with_mode**, and **recognize_region_with_config**.
- Provides **translate_region** and **translate_region_with_config** for the complete capture → OCR → translation flow.
- Returns **region_geometry** with the recognized and translated text so callers retain the source region metadata.
- Wraps capture, OCR, and translation failures in **CoreError**.

### raven-translation

- Defines **Language**, **TranslationRequest**, **TranslationResponse**, **TranslationError**, and the **TranslationEngine** trait.
- Provides an offline Argos Translate engine through a small Python JSON bridge.
- Provides a LibreTranslate-compatible HTTP engine.
- Keeps backend-specific details behind the common engine interface.

### raven-overlay

- Displays translated text in a native GTK4 window.
- Provides a scrollable, read-only text view with Copy and Close actions.
- Supports configurable initial dimensions and automatic timeout through **OverlayConfig**.
- Rejects empty or whitespace-only text before initializing GTK.
- Retains the region geometry argument for API compatibility, but does not use it to place the window.
- Leaves top-level window placement and stacking to the Wayland compositor; clients cannot request arbitrary screen coordinates or guaranteed always-on-top behavior on Wayland.

### raven-settings

- Defines the shared **AppSettings** model for translation, OCR, backend paths, LibreTranslate endpoint, and overlay preferences.
- Loads and saves JSON under the user's XDG configuration directory, falling back to **~/.config/raven-translate/settings.json**.
- Creates parent directories and writes settings through a temporary file followed by an atomic rename.
- Does not store API keys; secrets remain in environment variables.
- Shares the same configuration file between the CLI and the **raven-config** editor.

## Workspace structure

~~~text
raven-translate/
├── .github/workflows/ci.yml
├── crates/
│   ├── app/
│   │   └── src/
│   │       ├── bin/raven.rs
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
├── docs/
├── Cargo.toml
└── Cargo.lock
~~~

## Design constraints

- Keep external command execution explicit and avoid shell interpolation.
- Prefer in-memory image transfer between capture and OCR.
- Keep backend-specific translation behavior behind **TranslationEngine**.
- Make tests independent from a desktop session and heavyweight external models whenever practical.
- Keep application entry points thin; business logic remains in the domain crates.
- Treat compositor-controlled window placement as a platform constraint rather than promising unsupported positioning behavior.
