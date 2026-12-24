# Development guide

## Toolchain

The workspace uses Rust edition 2024 and a stable toolchain. Install Rust with rustup, then verify the toolchain:

~~~bash
rustc --version
cargo --version
~~~

## System dependencies

For a complete local capture-to-translation run, install:

- **slurp** and **grim** for Wayland region selection and capture.
- **tesseract** plus the language data required by your OCR request.
- A running Wayland session whose compositor supports the protocols required by the capture tools.

GTK4 development libraries are required when building the application and overlay crates. They are used by both **raven-config** and the native translation overlay.

Backend-specific runtime requirements:

- Python 3 with **argostranslate** installed in the interpreter selected for the Argos backend.
- An Argos data directory containing the installed language models and the runtime directories used by Argos.
- A reachable LibreTranslate-compatible endpoint when using the online backend.
- ImageMagick's **magick** command only when using the optional image preprocessing path.

These external runtime tools are not needed by the default mock-based unit and integration tests.

## Common commands

Run from the repository root:

~~~bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo build --workspace
~~~

Before opening a pull request, run formatting, workspace checks, and tests. CI runs formatting, workspace checks, and tests.

## Running the CLI

The application package provides the **raven-translate** executable and keeps **raven** as a backwards-compatible alias.

Run the CLI from the workspace:

~~~bash
cargo run -p raven-app --bin raven-translate -- --argos-dir /path/to/argos-data
~~~

The CLI selects a screen region, captures it, recognizes text, translates it, prints both texts, and opens the native GTK4 overlay unless overlay display is disabled.

The Argos data directory must contain the installed models and the **data**, **cache**, and **config** directories expected by the Argos runtime. Set **RAVEN_ARGOS_DIR** instead of passing **--argos-dir** to use an environment variable.

The selected Python interpreter must be the environment in which **argostranslate** is installed. Configure the **Python interpreter** field in **raven-config**, or set **RAVEN_ARGOS_PYTHON** to the full executable path (usually the environment's **bin/python**). The CLI checks the interpreter before opening the screen-region selector.

The bridge path can be overridden with **RAVEN_ARGOS_BRIDGE**. When no custom bridge is configured, the CLI uses the bridge embedded in the binary.

For LibreTranslate, pass **--engine libretranslate** and **--libretranslate-url**, or configure **RAVEN_LIBRETRANSLATE_URL**. An API key, when needed, is read from **RAVEN_LIBRETRANSLATE_API_KEY**.

Install the CLI command for direct shell use:

~~~bash
cargo install --path crates/app --bin raven-translate
raven-translate --help
~~~

The package also provides the legacy **raven** alias and the **raven-config** settings editor. Each binary must be selected separately when installing with Cargo:

~~~bash
cargo install --path crates/app --bin raven
cargo install --path crates/app --bin raven-config
~~~

Run **cargo run -p raven-app --bin raven-translate -- --help** to list the CLI options.

## Graphical settings editor

The **raven-config** binary opens a GTK4 settings window backed by the shared **AppSettings** model:

~~~bash
cargo run -p raven-app --bin raven-config
~~~

The editor uses four tabs: **Translation**, **OCR**, **Backend**, and **Overlay**. Language and OCR-mode selectors use compact GTK4 dropdowns. OCR language selection uses independent English and Persian checkboxes. File and folder fields open a separate native chooser window.

The Backend tab contains the Argos model directory, LibreTranslate URL, Python interpreter, and optional external bridge path. The Overlay tab controls visibility and the initial window dimensions. **Save changes** writes all tabs together; **Restore defaults** resets the form without changing the settings file until Save is pressed.

The editor runs natively on Wayland or X11 and does not require XWayland. API keys are intentionally not exposed by the editor; configure **RAVEN_LIBRETRANSLATE_API_KEY** in the environment. The available language list does not guarantee that every language pair is installed in Argos or supported by the remote server.

## Testing with real Wayland tools

A quick manual check outside the Rust application is:

~~~bash
region="$(slurp)" && grim -g "$region" -t png - | tesseract stdin stdout -l eng+fas --psm 3
~~~

This selects a region, captures it as PNG, and streams it directly to Tesseract. Change the language list to match the installed Tesseract language data.

To run the Rust example after creating or checking out **crates/core/examples/recognize_region.rs**:

~~~bash
cargo run -p raven-core --example recognize_region
~~~

The example is not currently shipped in the repository by default; the command works only when that example source exists in your working tree.

## Displaying a translation overlay

The **raven-overlay** crate uses a native GTK4 window:

~~~rust
use raven_overlay::show_overlay;

// After translate_region(...).await:
show_overlay(
    &result.translation.translated_text,
    &result.region_geometry,
)?;
~~~

The default window is 480 × 160 pixels. It is resizable, contains a scrollable read-only text view, and offers Copy and Close actions. It closes automatically after eight seconds. Use **OverlayConfig** and **show_overlay_with_config** to customize the initial dimensions and timeout.

The geometry argument is retained for API compatibility. On Wayland, clients cannot place top-level windows at arbitrary coordinates or guarantee always-on-top stacking; the compositor controls placement and stacking. See [Overlay](overlay.md) for the platform details.

GTK4 development libraries are required to build the overlay. Compiling and testing the workspace does not require a running desktop session.

## Persistent application settings

The **raven-settings** crate exposes **AppSettings::load_default** and **AppSettings::save_default** for the shared configuration file. The default path is **XDG_CONFIG_HOME/raven-translate/settings.json** when **XDG_CONFIG_HOME** is an absolute path, or **HOME/.config/raven-translate/settings.json** otherwise.

Test the settings crate independently:

~~~bash
cargo test -p raven-settings
~~~

The **raven-translate** CLI loads persisted preferences at startup. Saved settings provide defaults, supported environment variables override those values, and explicit CLI options take precedence over both.

Use **--save-settings** to persist the effective non-secret CLI configuration. Without it, one-time command-line overrides are not written back. API keys remain environment-only and are never written to the settings file. The **raven-config** GUI edits the same file.

## Argos integration tests

The real Argos integration test is ignored by default. Point it at the Python environment and Argos data directory:

~~~bash
RAVEN_ARGOS_PYTHON=/path/to/python RAVEN_ARGOS_DIR=/path/to/argos-data cargo test -p raven-translation --test argos -- --ignored
~~~

The Python interpreter must have **argostranslate** installed, and the configured Argos data root must contain the installed language models and writable runtime directories expected by Argos.

## Troubleshooting

For common runtime, GTK4, Argos, OCR, and Wayland issues, see the [Troubleshooting guide](troubleshooting.md).

## Contribution guidelines

- Keep changes focused on one crate or one cohesive feature.
- Add tests for new behavior; prefer mock executables or mock HTTP behavior over machine-specific dependencies.
- Do not commit local paths, model files, virtual environments, screenshots, or generated build output.
- Update the relevant documentation when public APIs, requirements, or workflows change.
- Keep pull requests reviewable and avoid unrelated formatting or refactoring.
