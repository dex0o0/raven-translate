# Raven Translate

**A modular, Rust-based screen text recognition and translation project.**

[![GitHub](https://img.shields.io/badge/GitHub-dex0o0%2Fraven--translate-black?logo=github)](https://github.com/dex0o0/raven-translate)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Raven Translate is an experimental Linux/Wayland-first project for selecting an area of the screen, extracting its text with OCR, translating that text, and presenting the result in an overlay.

The repository is a Rust workspace. Capture, OCR, translation, core orchestration, overlay, settings, and the command-line application are kept in separate crates or binaries so that each part can be developed and tested independently.

> **Project status:** region capture, OCR, translation, native GTK4 overlays, the CLI, persistent settings, and a graphical settings editor are implemented. A full translation-focused desktop workflow is still under development.

## Current capabilities

- **Wayland region capture:** use `slurp` to select a region and `grim` to capture it as PNG.
- **In-memory OCR:** pass captured PNG bytes to Tesseract through standard input, avoiding an intermediate screenshot file.
- **Core recognition and translation APIs:** capture a selected region, recognize its text, and translate it through one `raven-core` call.
- **Translation backends:** an offline Argos Translate bridge and a LibreTranslate-compatible HTTP backend.
- **Translation overlay:** display translated text in an native GTK4 window with copy, close, scrolling, and automatic timeout.
- **CLI application:** run the full capture → OCR → translation → overlay workflow with the `raven-translate` command.
- **Graphical settings editor:** configure translation, OCR, backend paths, and overlay preferences through a native GTK4 settings window.
- **Persistent settings:** a shared AppSettings model with XDG-aware JSON storage, used by both the CLI and graphical editor.
- **Portable tests and CI:** core tests use mock executables; the default test suite does not require a live Wayland session or installed translation models.

## Workspace layout

| Crate | Responsibility |
| --- | --- |
| `raven-app` | Runnable `raven` and `raven-config` binaries that connect the core pipeline, translation backend, overlay, and settings UI. |
| `raven-capture` | Wayland region selection and PNG capture using `slurp` and `grim`. |
| `raven-ocr` | Tesseract-based OCR for image paths and in-memory image bytes. |
| `raven-translation` | Shared translation types and Argos / LibreTranslate engines. |
| `raven-core` | Public API for composing screen capture, OCR, and translation. |
| `raven-overlay` | Displays translated text in a native GTK4 window. |
| `raven-settings` | Shared persistent application preferences with XDG-aware JSON storage. |

More detail: [Architecture](docs/architecture.md), [Development guide](docs/development.md), [Translation engines](docs/translation.md), [Overlay](docs/overlay.md), and [Persistent settings](docs/settings.md).

## Requirements

- Stable Rust toolchain (edition 2024).
- A Linux Wayland session for interactive region capture.
- `slurp` and `grim` available in `PATH`.
- Tesseract OCR and the language data for the languages you want to recognize.
- GTK4 development libraries for the graphical settings editor.
- GTK4 development libraries for the native translation overlay.
- Python 3 and the `argostranslate` package only when using the Argos backend.
- An Argos data directory containing the required installed language models, configured with `--argos-dir` or `RAVEN_ARGOS_DIR`.
- Access to a LibreTranslate-compatible server only when using that backend.

The capture and OCR libraries invoke external programs directly. The current capture backend is Wayland-specific; non-Wayland platform backends are not implemented yet.

## Getting started

Clone the repository:

```bash
git clone https://github.com/dex0o0/raven-translate.git
cd raven-translate
```

Check, build, and test the workspace:

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo build --workspace
```

The default test suite is designed to run without a real Wayland session, `slurp`, `grim`, Tesseract, Python Argos packages, or downloaded translation models. Tests that need a real external service or installed Argos models are opt-in.

## Graphical settings editor

Install GTK4 development libraries, then open the settings window:

```bash
cargo run -p raven-app --bin raven-config
```

The editor uses four GTK4 notebook tabs: **Translation**, **OCR**, **Backend**, and **Overlay**. Language and OCR-mode selectors use compact, scrollable GTK4 dropdowns. File and folder selection opens a separate native chooser; no XWayland embedding is needed.

The **Backend** tab keeps the Argos model folder, LibreTranslate URL, Python interpreter, and optional bridge script together. These are distinct engine settings, not duplicates. The **Overlay** tab contains visibility and independent width/height controls. The editor uses compact controls and plain text tabs/buttons without decorative icons or oversized field tooltips.

**Save changes** updates the same XDG configuration file used by `raven`; **Restore defaults** only resets the form until you save. The available language list is a picker, not a guarantee that every language pair exists in the selected Argos models or LibreTranslate server.

API keys are intentionally not shown or stored by the editor. Configure `RAVEN_LIBRETRANSLATE_API_KEY` in the environment when your LibreTranslate server requires one.

## Run the application

The CLI reads source and target languages from persistent settings by default (English to Persian on a fresh installation). OCR defaults to English plus Persian, and the Argos backend is selected by default. You can still override every preference with CLI options:

```bash
cargo run -p raven-app --bin raven-translate -- \
  --source-language en \
  --target-language fa \
  --argos-dir /path/to/argos-data
```

The `raven-translate` command selects a screen region, captures it, recognizes the text, translates it, prints both texts, and displays the translation in a native GTK4 window.

The CLI reads saved preferences from
`$XDG_CONFIG_HOME/raven-translate/settings.json` (or
`~/.config/raven-translate/settings.json`). Source and target language flags
can be omitted when configured in the settings file. Saved values are
overridden by supported environment variables and then by explicit CLI flags.
Use `--save-settings` to persist the effective settings; one-time overrides
are not saved automatically. API keys remain environment-only. The same
settings file is read by the `raven-translate` executable on every launch.

Useful options:

| Option | Description |
| --- | --- |
| `--engine argos` | Use the offline Argos backend (default). |
| `--engine libretranslate` | Use a LibreTranslate-compatible endpoint. |
| `--ocr-languages eng+fas` | Set Tesseract languages; supported codes are `eng` and `fas`. |
| `--ocr-mode auto` | Select Tesseract page segmentation: `auto`, `block`, or `line`. |
| `--overlay-width 480` | Set the overlay width in pixels (default: 480). |
| `--overlay-height 160` | Set the overlay height in pixels (default: 160). |
| `--no-overlay` | Print the result without opening the GTK4 overlay window. |
| `--overlay` | Show the overlay even when it is disabled in saved settings. |
| `--save-settings` | Save the effective non-secret settings for future runs. |
| `--help` | Show all available options. |

For LibreTranslate:

```bash
RAVEN_LIBRETRANSLATE_API_KEY=your-key \
cargo run -p raven-app -- \
  --engine libretranslate \
  --libretranslate-url https://translate.example \
  --source-language en \
  --target-language fa
```

The API key is read from `RAVEN_LIBRETRANSLATE_API_KEY` instead of a command-line argument so it is not exposed in shell history or the process argument list.

To install the executable into Cargo's binary directory and run it directly:

```bash
cargo install --path crates/app --bin raven-translate
raven-translate
```

The legacy `raven` executable name remains available as a compatibility alias. The settings editor can be installed separately with `cargo install --path crates/app --bin raven-config`.

The Argos Python interpreter and bridge can be overridden with `RAVEN_ARGOS_PYTHON` and `RAVEN_ARGOS_BRIDGE`. The bridge script is embedded in the CLI binary and materialized in the temporary directory when no override is provided. The selected Python interpreter must have `argostranslate` installed; the CLI checks this before opening the screen-region selector and reports which interpreter needs configuration.

## Screen capture and OCR APIs

The capture API starts `slurp`, passes its selected geometry to `grim`, and keeps the returned PNG bytes in memory. It does not invoke a shell or write a temporary screenshot file.

The core API combines capture and OCR:

```rust
use raven_core::{recognize_region, OcrLanguage};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = recognize_region(&[
        OcrLanguage::English,
        OcrLanguage::Persian,
    ])?;

    println!("{text}");
    Ok(())
}
```

This call requires a running Wayland session and the capture/OCR tools listed above. For custom executable paths or deterministic tests, use `recognize_region_with_config` with explicit `CaptureConfig` and `OcrConfig` values.

For OCR from an existing image file or PNG bytes, see the API examples in [Architecture](docs/architecture.md).

## Translation API

The `raven-translation` crate defines a shared `TranslationEngine` interface and request/response types. The offline `ArgosEngine` uses the Python bridge in `crates/translation/python/argos_bridge.py`. Configure it with the Python interpreter, bridge path, and Argos data root:

```rust
use raven_translation::{ArgosEngine, Language, TranslationEngine, TranslationRequest};

let engine = ArgosEngine::new(
    "python3",
    "crates/translation/python/argos_bridge.py",
    "/path/to/argos-data",
);
let request = TranslationRequest::new("Hello world", Language::English, Language::Persian);
let response = futures_executor::block_on(engine.translate(&request))?;
println!("{}", response.translated_text);
```

The `raven-core` crate re-exports the engine types and provides an async `translate_text` function, allowing application code to use any `TranslationEngine` without depending on a specific backend. The default test suite validates the Argos bridge protocol with a mock Python executable and does not require installed models.

## Translation Engines

| Engine | Type | Description |
| --- | --- | --- |
| Argos Translate | Offline | Local translation without an external translation API |
| LibreTranslate | Online | Translation through a LibreTranslate-compatible server |

## Development status

This project is experimental. Public APIs and crate boundaries may change as the application workflow is completed. Contributions, bug reports, and focused improvements are welcome.

## License

Distributed under the [MIT License](LICENSE).
