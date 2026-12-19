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
- **Online Translation** — Integration with LibreTranslate.
- **Modular Architecture** — Independent crates for easier development and maintenance.
- **Overlay System** — Dedicated crate for displaying translated content.
- **Configurable Settings** — A separate settings module for application configuration.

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
├── Cargo.toml
└── Cargo.lock
```

## Requirements

- Rust toolchain (stable)
- Tesseract OCR
- Python 3 (for the Argos Translate bridge)
- Argos Translate and the required language models for offline translation
- A LibreTranslate instance for online translation

## Getting Started

Clone the repository:

```bash
git clone https://github.com/dex0o0/raven-translate.git
cd raven-translate
```

Build the workspace:

```bash
cargo build --workspace
```

Check the project:

```bash
cargo check --workspace
```

Run tests:

```bash
cargo test --workspace
```

## Translation Engines

| Engine          | Type    | Description                                           |
| --------------- | ------- | ----------------------------------------------------- |
| Argos Translate | Offline | Local translation without an external translation API |
| LibreTranslate  | Online  | Translation through a LibreTranslate server           |

## Development Status

Raven Translate is currently under active development. Features, architecture, and APIs may change as the project evolves.

Contributions, suggestions, and bug reports are welcome.

## License

Distributed under the [MIT License](LICENSE).

---

**Built with Rust.**
