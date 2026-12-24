# Raven Translate

**A modular, Rust-based screen text recognition and translation project.**

[![GitHub](https://img.shields.io/badge/GitHub-dex0o0%2Fraven--translate-black?logo=github)](https://github.com/dex0o0/raven-translate)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Raven Translate is an experimental Wayland-first project for selecting an area of the screen, extracting its text with OCR, translating that text, and eventually presenting the result in an overlay.

The repository is a Rust workspace. Capture, OCR, translation, core orchestration, overlay, and settings are kept in separate crates so that each part can be developed and tested independently.

> **Project status:** the region-capture, OCR, translation, and basic translated-text overlay components are implemented. A complete desktop application and settings integration are still under development.

## Current capabilities

- **Wayland region capture:** use `slurp` to select a region and `grim` to capture it as PNG.
- **In-memory OCR:** pass captured PNG bytes to Tesseract through standard input, avoiding an intermediate screenshot file.
- **Core recognition API:** capture a selected region and recognize it through one `raven-core` call.
- **Translation backends:** an offline Argos Translate bridge and a LibreTranslate-compatible HTTP backend.
- **Translation overlay:** display translated text in an always-on-top YAD window positioned below the selected screen region.
- **Portable tests and CI:** core tests use mock executables; the default test suite does not require a live Wayland session or installed translation models.

## Workspace layout

| Crate | Responsibility |
| --- | --- |
| `raven-capture` | Wayland region selection and PNG capture using `slurp` and `grim`. |
| `raven-ocr` | Tesseract-based OCR for image paths and in-memory image bytes. |
| `raven-translation` | Shared translation types and Argos / LibreTranslate engines. |
| `raven-core` | Public API for composing screen capture and OCR; translation engines remain independently usable through `raven-translation`. |
| `raven-overlay` | Displays translated text in a positioned YAD overlay window. |
| `raven-settings` | Reserved for application configuration. |

More detail: [Architecture](docs/architecture.md), [Development guide](docs/development.md), [Translation engines](docs/translation.md), and [Overlay](docs/overlay.md).

## Requirements

- Stable Rust toolchain (edition 2024).
- A Wayland compositor for interactive region capture.
- `slurp` and `grim` available in `PATH`.
- Tesseract OCR and the language data for the languages you want to recognize.
- YAD (`yad`) to display translated text in the overlay.
- Python 3 and the `argostranslate` package only when using the Argos backend.
- Access to a LibreTranslate-compatible server only when using that backend.

The capture and OCR libraries invoke external programs directly; they do not require a particular Linux distribution.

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

## Screen capture and OCR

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

## Running Argos integration tests

Argos integration tests are ignored by default because they require a local Python environment and installed language models. Set:

- `RAVEN_ARGOS_PYTHON`: Python interpreter containing `argostranslate` (defaults to `python3`).
- `RAVEN_ARGOS_DIR`: Argos data root containing the engine's `data`, `cache`, and `config` directories.

Then run:

```bash
RAVEN_ARGOS_PYTHON=/path/to/python \
RAVEN_ARGOS_DIR=/path/to/argos-data \
cargo test -p raven-translation --test argos -- --ignored
```

The two input-validation tests remain part of the normal test suite and do not launch Python. The mock bridge tests also run without installed Argos models.

## Translation API

The `raven-translation` crate defines a shared `TranslationEngine` interface and request/response types. The offline `ArgosEngine` uses the Python bridge in `crates/translation/python/argos_bridge.py`. Configure it with the Python interpreter, bridge path, and Argos data root:

```rust
use raven_translation::{ArgosEngine, Language, TranslationEngine, TranslationRequest};

let engine = ArgosEngine::new(
    "python3",
    concat!(env!("CARGO_MANIFEST_DIR"), "/python/argos_bridge.py"),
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
