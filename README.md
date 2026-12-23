# Raven Translate

**A modular screen translation tool built with Rust.**

[![GitHub](https://img.shields.io/badge/GitHub-dex0o0%2Fraven--translate-black?logo=github)](https://github.com/dex0o0/raven-translate)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Raven Translate is an experimental screen translation application designed to recognize text on your screen, translate it, and display the result through an overlay.

The project is built as a modular Rust workspace, with separate crates for OCR, core functionality, overlay rendering, settings, and translation engines.

## Features

- **Screen OCR** — Extract text from screen content using Tesseract.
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
- Tesseract OCR (for OCR operations)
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

The default test suite does not require Tesseract, ImageMagick, Python, or installed translation models.

### Running Argos integration tests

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
