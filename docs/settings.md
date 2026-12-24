# Persistent settings

The **raven-settings** crate provides a serializable configuration model and persistent JSON storage for Raven Translate. It is intentionally independent of the CLI and GUI layers so both can share the same preferences.

## Configuration path

The default path follows the XDG Base Directory convention:

- **XDG_CONFIG_HOME/raven-translate/settings.json** when **XDG_CONFIG_HOME** is set to an absolute path.
- Otherwise, **HOME/.config/raven-translate/settings.json**.

The parent directory is created automatically when settings are saved. On Unix, the newly-created settings file is restricted to owner read/write permissions.

## Stored preferences

**AppSettings** contains the translation engine and language choices, OCR languages and mode, Argos paths, LibreTranslate endpoint, overlay visibility, and overlay dimensions. API keys are deliberately excluded. Keep **RAVEN_LIBRETRANSLATE_API_KEY** in the environment rather than storing it in the general settings file.

The default values match the current application defaults: Argos, English to Persian, English and Persian OCR, automatic OCR mode, overlay enabled, and a 480 × 160 overlay.

## Rust API

Load the default settings (a missing file returns defaults):

~~~rust
use raven_settings::AppSettings;

let mut settings = AppSettings::load_default()?;
settings.overlay_width = 560;
settings.overlay_height = 180;
settings.save_default()?;
~~~

For tests or callers that manage their own paths, use **load_from** and **save_to**.

Malformed JSON and invalid values return an **io::Error**; they are not silently replaced with defaults. Writes use a temporary sibling file followed by a rename, avoiding partially-written configuration files.

## Graphical editor

Run the settings window from the repository root:

~~~bash
cargo run -p raven-app --bin raven-config
~~~

The editor is built with GTK4 and organized into four tabs: **Translation**, **OCR**, **Backend**, and **Overlay**. Language and OCR-mode selectors use GTK4 dropdowns. File and folder fields use a separate native chooser window.

- Source and target languages are dropdowns showing language names and their language codes. Automatic source detection is available for compatible engines such as LibreTranslate; Argos requires an explicit source language.
- English and Persian OCR are separate checkboxes, and the OCR segmentation mode is selected independently.
- The Backend tab contains the Argos model directory, LibreTranslate server URL, Python interpreter, and optional external bridge path.
- The Overlay tab contains visibility and independent width and height controls.

The language picker offers common language codes and preserves a previously saved custom code as an **Other** choice. The selected Argos models or remote LibreTranslate server must still support the chosen language pair.

**Save changes** writes all tabs through **AppSettings::save_default**. **Restore defaults** resets the working form only; the configuration file is not changed until Save is pressed. Cancel leaves the existing settings intact.

GTK4 development libraries are required to build the settings editor. The editor runs natively on Wayland and X11 and does not require XWayland. API keys are intentionally not exposed in the form or written to the settings file; keep them in environment variables.

## CLI integration

The **raven-translate** command loads this file at startup. The legacy **raven** executable is a backwards-compatible alias. On a first run, or when the file does not exist, the defaults above are used. Source and target language flags are optional unless you want to override the saved values.

Configuration precedence is:

1. Saved settings file.
2. Supported environment variables.
3. Explicit command-line options.

The supported environment variables include **RAVEN_ARGOS_DIR**, **RAVEN_ARGOS_PYTHON**, **RAVEN_ARGOS_BRIDGE**, and **RAVEN_LIBRETRANSLATE_URL**. The API key is read only from **RAVEN_LIBRETRANSLATE_API_KEY** and is never persisted.

Use **--save-settings** to save the effective, non-secret preferences after applying environment and command-line overrides. Without this flag, a one-time CLI override does not modify the settings file. Use **--overlay** or **--no-overlay** to override the saved overlay visibility for one run.
