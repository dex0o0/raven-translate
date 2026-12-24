# Raven Translate

[English](README.md) | [فارسی](README.fa.md)

**A modular, Rust-based screen text recognition and translation project.**

[![GitHub](https://img.shields.io/badge/GitHub-dex0o0%2Fraven--translate-black?logo=github)](https://github.com/dex0o0/raven-translate)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Raven Translate is an experimental, Linux/Wayland-first application for selecting an area of the screen, recognizing its text with OCR, translating it, and presenting the result in a native overlay.

The project is a Rust workspace. Capture, OCR, translation, orchestration, presentation, settings, and application entry points are separated into focused crates and binaries.

> **Project status:** region capture, OCR, Argos and LibreTranslate backends, the GTK4 translation overlay, the CLI, persistent settings, and the GTK4 settings editor are implemented. A broader translation-focused desktop workflow is still under development.

## Current capabilities

- **Wayland region capture:** select a screen region with **slurp** and capture it as PNG with **grim**.
- **In-memory OCR:** send captured PNG bytes to Tesseract through standard input without creating an intermediate screenshot file.
- **Core pipeline:** combine region capture, OCR, and translation through the **raven-core** API.
- **Translation backends:** use local Argos Translate models or a LibreTranslate-compatible HTTP server.
- **Native translation overlay:** show translated text in a compact GTK4 window with scrolling, Copy and Close actions, and an automatic timeout.
- **Command-line application:** run the complete capture → OCR → translation → overlay workflow with **raven-translate**.
- **Graphical settings editor:** configure translation, OCR, backend paths, and overlay preferences in a native GTK4 window.
- **Shared persistent settings:** the CLI and settings editor use the same XDG-aware JSON configuration file.
- **Portable tests:** the default tests use mocks where practical and do not require a live Wayland session or downloaded translation models.

## Workspace layout

| Crate | Responsibility |
| --- | --- |
| **raven-app** | Provides the **raven-translate** CLI, the backwards-compatible **raven** alias, and the **raven-config** settings editor. |
| **raven-capture** | Wayland region selection and PNG capture using **slurp** and **grim**. |
| **raven-ocr** | Tesseract-based OCR for image paths and in-memory image bytes. |
| **raven-translation** | Shared translation types and Argos / LibreTranslate engines. |
| **raven-core** | Public API for composing screen capture, OCR, and translation. |
| **raven-overlay** | Native GTK4 translation window. |
| **raven-settings** | Shared persistent application preferences with XDG-aware JSON storage. |

## Requirements

### Build requirements

- Stable Rust toolchain (edition 2024).
- GTK4 development libraries when building **raven-app** or **raven-overlay**.
- A C toolchain and the platform build dependencies required by GTK4.

### Runtime requirements

- A Linux Wayland session for the current interactive capture backend.
- **slurp** and **grim** available in PATH.
- Tesseract OCR and the language data for the languages you want to recognize.
- For Argos: Python 3, the **argostranslate** package in the configured interpreter, and an Argos data directory with the required installed language models.
- For LibreTranslate: access to a reachable LibreTranslate-compatible server.

The GTK4 settings editor and overlay run natively on Wayland or X11. The current screen capture backend is Wayland-specific; a graphical X11 session alone is not enough to run the full capture workflow.

## Getting started

Clone the repository:

~~~bash
git clone https://github.com/dex0o0/raven-translate.git
cd raven-translate
~~~

Check, build, and test the workspace:

~~~bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo build --workspace
~~~

The default test suite is designed to run without a real Wayland session, slurp, grim, Tesseract, Python Argos packages, or downloaded translation models. Tests that need a real external service or installed Argos models are opt-in.

## Graphical settings editor

Install GTK4 development libraries, then open the settings window:

~~~bash
cargo run -p raven-app --bin raven-config
~~~

The editor is organized into four tabs: **Translation**, **OCR**, **Backend**, and **Overlay**. Language and OCR-mode selectors use compact GTK4 dropdowns; OCR languages are selected independently. File and folder fields open a separate native chooser window.

The **Backend** tab groups the Argos model directory, LibreTranslate URL, Python interpreter, and optional bridge script. The **Overlay** tab contains visibility and independent width and height controls.

**Save changes** writes all tabs to the shared settings file. **Restore defaults** resets the form but does not write the file until you save. API keys are intentionally not exposed or stored by the editor; configure **RAVEN_LIBRETRANSLATE_API_KEY** in the environment when required.

## Run the application

The CLI reads source and target languages from persistent settings by default. A fresh configuration uses English as the source and Persian as the target. OCR defaults to English plus Persian, and Argos is the default translation backend.

Run a translation with Argos:

~~~bash
cargo run -p raven-app --bin raven-translate -- --argos-dir /path/to/argos-data
~~~

The CLI selects a screen region, captures it, recognizes the text, translates it, prints both texts, and optionally displays the GTK4 overlay.

The CLI reads settings from:

- **$XDG_CONFIG_HOME/raven-translate/settings.json**, when XDG_CONFIG_HOME is an absolute path.
- Otherwise, **~/.config/raven-translate/settings.json**.

Saved settings provide defaults. Supported environment variables override saved values, and explicit CLI options take precedence over both. Use **--save-settings** to persist the effective non-secret settings; one-time CLI overrides are not saved automatically.

Useful options:

| Option | Description |
| --- | --- |
| **--engine argos** | Use the offline Argos backend (default). |
| **--engine libretranslate** | Use a LibreTranslate-compatible endpoint. |
| **--source-language en** | Set the source language; **auto** is supported only by compatible backends such as LibreTranslate. |
| **--target-language fa** | Set the target language. |
| **--ocr-languages eng+fas** | Set Tesseract languages; currently supported codes are **eng** and **fas**. |
| **--ocr-mode auto** | Select Tesseract page segmentation: **auto**, **block**, or **line**. |
| **--overlay-width 480** | Set the overlay's initial width in pixels. |
| **--overlay-height 160** | Set the overlay's initial height in pixels. |
| **--no-overlay** | Print the result without opening the GTK4 overlay. |
| **--overlay** | Show the overlay even when it is disabled in saved settings. |
| **--save-settings** | Save the effective non-secret settings for future runs. |
| **--help** | Show all available options. |

For LibreTranslate, configure the endpoint and optional API key:

~~~bash
RAVEN_LIBRETRANSLATE_API_KEY=your-key cargo run -p raven-app --bin raven-translate -- --engine libretranslate --libretranslate-url https://translate.example
~~~

The API key is read from **RAVEN_LIBRETRANSLATE_API_KEY**, not a command-line argument, so it is not exposed in shell history or the process argument list.

### Install the binaries

Install the CLI:

~~~bash
cargo install --path crates/app --bin raven-translate
raven-translate
~~~

The legacy **raven** executable remains available in the package as a compatibility alias. Install it separately only when you need that command name:

~~~bash
cargo install --path crates/app --bin raven
~~~

Install the settings editor independently:

~~~bash
cargo install --path crates/app --bin raven-config
raven-config
~~~

The selected Argos Python interpreter must have **argostranslate** installed. Configure its executable path in **Backend → Python interpreter** or with **RAVEN_ARGOS_PYTHON**. The CLI checks the selected interpreter before opening the region selector and reports which interpreter needs configuration.

The interpreter and bridge can be overridden with **RAVEN_ARGOS_PYTHON** and **RAVEN_ARGOS_BRIDGE**. The default bridge script is embedded in the CLI binary and materialized in the temporary directory when no custom bridge path is configured.

## Overlay behavior and Wayland limitations

The translation overlay is a native GTK4 window. Its default size is 480 × 160 pixels; it is resizable, displays read-only scrollable text, provides Copy and Close actions, and closes automatically after eight seconds.

The selected region geometry remains in the public overlay function signature for compatibility. GTK4 clients on Wayland cannot position top-level windows at arbitrary screen coordinates or guarantee always-on-top stacking. The compositor decides where the window appears and how it is stacked. See [Overlay documentation](docs/overlay.md) for details.

## Screen capture and OCR APIs

The capture API starts **slurp**, passes its selected geometry to **grim**, and keeps the returned PNG bytes in memory. It does not invoke a shell or write a temporary screenshot file.

The core API combines capture and OCR:

~~~rust
use raven_core::{recognize_region, OcrLanguage};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = recognize_region(&[
        OcrLanguage::English,
        OcrLanguage::Persian,
    ])?;

    println!("{text}");
    Ok(())
}
~~~

This call requires a running Wayland session and the capture/OCR tools listed above. For custom executable paths or deterministic tests, use **recognize_region_with_config** with explicit **CaptureConfig** and **OcrConfig** values.

## Translation API

The **raven-translation** crate defines a shared **TranslationEngine** interface and request/response types. The offline **ArgosEngine** uses the Python JSON bridge in **crates/translation/python/argos_bridge.py**.

The **raven-core** crate re-exports the engine types and provides an async **translate_text** function, allowing application code to use either backend through the same interface. The default test suite validates the Argos bridge protocol with a mock Python executable and does not require installed models.

For backend configuration and API examples, see [Translation engines](docs/translation.md).

## Documentation

- [Architecture](docs/architecture.md)
- [Development guide](docs/development.md)
- [Translation engines](docs/translation.md)
- [Overlay behavior](docs/overlay.md)
- [Persistent settings](docs/settings.md)
- [Troubleshooting](docs/troubleshooting.md)

## Development status

This project is experimental. Public APIs and crate boundaries may change as the application workflow is completed. Contributions, bug reports, and focused improvements are welcome.

## License

Distributed under the [MIT License](LICENSE).
