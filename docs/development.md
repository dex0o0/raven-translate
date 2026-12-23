# Development guide

## Toolchain

The workspace uses Rust edition 2024 and a stable toolchain. Install Rust with rustup, then verify the toolchain:

```bash
rustc --version
cargo --version
```

## System dependencies

For a complete local capture-to-text run, install:

- `slurp` and `grim` for Wayland region selection and capture.
- `tesseract` plus the language data required by your OCR request.
- A running Wayland session whose compositor supports the protocols required by the capture tools.

Optional dependencies:

- Python 3 and `argostranslate` for the Argos backend.
- A reachable LibreTranslate-compatible endpoint for the online backend.
- ImageMagick's `magick` command only if using the optional image preprocessing path.

These external tools are not needed by the default mock-based unit and integration tests.

## Common commands

Run from the repository root:

```bash
# Formatting
cargo fmt --all -- --check

# Compile every workspace target
cargo check --workspace --all-targets

# Run the default test suite
cargo test --workspace

# Build all workspace crates
cargo build --workspace
```

Before opening a pull request, run formatting, workspace checks, and tests. CI runs the same three validation steps (format, check, test).

## Testing with real Wayland tools

A quick manual check outside the Rust application is:

```bash
region="$(slurp)" &&
grim -g "$region" -t png - |
tesseract stdin stdout -l eng+fas --psm 3
```

This selects a region, captures it as PNG, and streams it directly to Tesseract. Change the language list to match the installed Tesseract language data.

To run the Rust example after creating or checking out `crates/core/examples/recognize_region.rs`:

```bash
cargo run -p raven-core --example recognize_region
```

The example is not currently shipped in the repository by default; the command works only when that example source exists in your working tree.

## Argos integration tests

The real Argos integration test is ignored by default. Point it at the Python environment and Argos data directory:

```bash
RAVEN_ARGOS_PYTHON=/path/to/python \
RAVEN_ARGOS_DIR=/path/to/argos-data \
cargo test -p raven-translation --test argos -- --ignored
```

The Python interpreter must have `argostranslate` installed, and the configured Argos data root must contain the installed language models and writable runtime directories expected by Argos.

## Contribution guidelines

- Keep changes focused on one crate or one cohesive feature.
- Add tests for new behavior; prefer mock executables or mock HTTP behavior over machine-specific dependencies.
- Do not commit local paths, model files, virtual environments, screenshots, or generated build output.
- Update the relevant documentation when public APIs, requirements, or workflows change.
- Keep pull requests reviewable and avoid unrelated formatting or refactoring.
