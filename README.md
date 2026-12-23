# Raven Translate

**A modular screen translation tool built with Rust.**

[![GitHub](https://img.shields.io/badge/GitHub-dex0o0%2Fraven--translate-black?logo=github)](https://github.com/dex0o0/raven-translate)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Raven Translate is an experimental screen translation application designed to recognize text on your screen, translate it, and display the result through an overlay.

The project is built as a modular Rust workspace, with separate crates for screen capture, OCR, core functionality, overlay rendering, settings, and translation engines.

## Features

- **Screen Capture** — Select a screen region on Wayland using `slurp` and capture it with `grim`.
- **In-memory OCR** — Send captured PNG bytes directly to Tesseract through standard input, without creating an intermediate image file.
- **One-call Region Recognition** — Capture a selected screen region and extract its text through the `raven-core` API.
- **Multiple Translation Engines** — Support for offline and online translation backends.
- **Offline Translation** — Integration with Argos Translate.
- **Online Translation** — Translation through a LibreTranslate-compatible server.
- **Modular Architecture** — Independent crates for easier development and maintenance.
- **Overlay System** — Dedicated crate for displaying translated content.
- **Configurable Settings** — A separate crate for application configuration.

## Architecture

```text
raven-translate/
├── crates/
│   ├── capture/
│   ├── core/
│   ├── ocr/
│   ├── overlay/
│   ├── settings/
│   └── translation/
│       ├── engines/
│       └── python/
├── .github/
│   └── workflows/
│       └── ci.yml
├── Cargo.toml
└── Cargo.lock
```

## Requirements

- Stable Rust toolchain
- A Wayland compositor with the required capture protocols
- `slurp` and `grim` available in `PATH` for region capture
- Tesseract OCR with the required language data (for OCR operations)
- Python 3 and Argos Translate (for the offline Argos engine)
- A LibreTranslate-compatible server (for online translation)

## Getting Started

Clone the repository:

```bash
git clone https://github.com/dex0o0/raven-translate.git
cd raven-translate
```

Build and check the workspace:

```bash
cargo check --workspace
cargo build --workspace
```

Run the automated tests:

```bash
cargo test --workspace
```

The default test suite does not require a running Wayland session, `slurp`, `grim`, Tesseract, ImageMagick, Python, or installed translation models. External command execution is covered with small test executables.

## Screen Capture

The `raven-capture` crate provides an interactive Wayland region capture API. It runs `slurp` to select a rectangle and passes the returned geometry directly to `grim`. The PNG bytes are kept in memory; no shell command or temporary screenshot file is used.

## OCR

The `raven-ocr` crate supports both image paths and encoded image bytes. For in-memory images, the bytes are sent to Tesseract using its `stdin` input mode. The command-line interface supports `stdin` as the input image source and `stdout` as the output destination.

```rust
use raven_ocr::{extract_text_from_bytes, OcrLanguage};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let png_bytes = std::fs::read("/tmp/raven-region.png")?;
    let text = extract_text_from_bytes(
        &png_bytes,
        &[OcrLanguage::English, OcrLanguage::Persian],
    )?;

    println!("{text}");
    Ok(())
}
```

## End-to-end Region Recognition

The `raven-core` crate combines screen capture and OCR behind one API:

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

For custom executable locations or tests, use `recognize_region_with_config` with explicit `CaptureConfig` and `OcrConfig` values.

The current capture backend is Wayland-only. Other desktop backends can be added behind the same crate boundary later.

## Running Argos integration tests

The Argos integration tests are ignored by default because they require a local Python environment and installed language models. Set the following variables to run them:

- `RAVEN_ARGOS_PYTHON` — path to the Python interpreter containing `argostranslate` (optional; defaults to `python3`).
- `RAVEN_ARGOS_DIR` — Argos data root. The directory should contain the `data`, `cache`, and `config` directories used by the engine.

Then run:

```bash
RAVEN_ARGOS_PYTHON=/path/to/python \
RAVEN_ARGOS_DIR=/path/to/argos-data \
cargo test -p raven-translation --test argos -- --ignored
```

The two input-validation tests remain part of the normal test suite and do not launch Python.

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

## Development Status

Raven Translate is experimental and under active development. Features, architecture, and APIs may change.

Contributions, suggestions, and bug reports are welcome.

## License

Distributed under the [MIT License](LICENSE).
