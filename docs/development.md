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

- GTK4 development libraries for the graphical settings editor.
- YAD (`yad`) for the positioned translation overlay.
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

# Build all workspace crates and binaries
cargo build --workspace
```

Before opening a pull request, run formatting, workspace checks, and tests. CI runs the same three validation steps (format, check, test).

## Running the CLI

The application package provides the `raven-translate` executable and keeps
`raven` as a compatibility alias. A complete Argos-based run is:

```bash
cargo run -p raven-app --bin raven-translate -- \
  --source-language en \
  --target-language fa \
  --argos-dir /path/to/argos-data
```

The CLI selects a screen region, captures it, recognizes text, translates it, prints both texts, and opens the YAD overlay. Use `--no-overlay` to run the pipeline without YAD.

The Argos directory must contain the `data`, `cache`, and `config` subdirectories used by Argos. Set `RAVEN_ARGOS_DIR` instead of passing `--argos-dir` to use an environment variable. The interpreter and bridge path can be overridden with `RAVEN_ARGOS_PYTHON` and `RAVEN_ARGOS_BRIDGE`. The selected Python interpreter must also be the environment in which `argostranslate` is installed. The CLI checks this before starting screen capture; use the **Python interpreter** field in `raven-config` to point to that environment's `bin/python`.

For LibreTranslate, pass `--engine libretranslate` and `--libretranslate-url`. An API key, when needed, is read from `RAVEN_LIBRETRANSLATE_API_KEY`.

To install the CLI command for direct use from your shell:

```bash
cargo install --path crates/app --bin raven-translate
raven-translate
```

Install the settings editor independently with `cargo install --path crates/app --bin raven-config`.

Run `cargo run -p raven-app --bin raven-translate -- --help` to list all supported options.

## Graphical settings editor

The `raven-config` binary opens a GTK4 settings window backed by the shared `AppSettings` model:

```bash
cargo run -p raven-app --bin raven-config
```

The editor uses four GTK4 notebook tabs: **Translation**, **OCR**, **Backend**,
and **Overlay**. Language and OCR-mode selectors use compact, scrollable
GTK4 dropdowns. OCR language selection uses individual English and Persian
checkboxes. File and folder fields open a separate native chooser. Tab/button
icons and long field hover tooltips are intentionally omitted.

The Backend tab keeps the Argos model directory, LibreTranslate URL, Python
interpreter, and optional external bridge path together. These are separate
engine-specific settings. The notebook's **Save changes** button saves all
tabs together; **Restore defaults** resets every tab without writing the
settings file until Save is pressed.

GTK4 development libraries are required to build this binary. The settings editor runs natively on Wayland or X11 and does not require XWayland. YAD remains an optional runtime dependency for the translation overlay. The editor intentionally does not expose API keys; configure `RAVEN_LIBRETRANSLATE_API_KEY` in the environment. The offered language list does not guarantee that the configured offline models or remote server support every language pair.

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

## Displaying a translation overlay

The `raven-overlay` crate uses YAD as a lightweight external window presenter.
Install YAD using your distribution's package manager, then pass the selected
region geometry returned by `RegionTranslationResult`:

```rust
use raven_overlay::show_overlay;

// After translate_region(...).await:
show_overlay(
    &result.translation.translated_text,
    &result.region_geometry,
)?;
```

The overlay appears below the selected region, stays above other windows, and
closes after its default eight-second timeout. Use `OverlayConfig` and
`show_overlay_with_config` to customize the YAD executable, dimensions,
timeout, or vertical offset. The overlay call blocks until the window closes
or times out.

YAD is an optional runtime dependency unless you use the settings editor or overlay. Compiling and testing the workspace does not require a running desktop session or an installed YAD binary.

## Persistent application settings

The raven-settings crate exposes `AppSettings::load_default` and
`AppSettings::save_default` for the shared configuration file. The default
path is `XDG_CONFIG_HOME/raven-translate/settings.json`, or
`HOME/.config/raven-translate/settings.json` when XDG config home is not
set to an absolute path.

The settings crate can be tested independently:

    cargo test -p raven-settings

The `raven-translate` CLI loads persisted preferences at startup. Saved settings provide
defaults, supported environment variables override those values, and explicit
CLI options take precedence over both. Source and target language flags are
optional when usable values are present in the settings file.

Use `--save-settings` to persist the effective non-secret CLI configuration.
Without it, one-time command-line overrides are not written back. API keys
remain environment-only and are never written to the settings file. The
`raven-config` GUI edits the same settings file directly.

## Argos integration tests

The real Argos integration test is ignored by default. Point it at the Python
environment and Argos data directory:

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
