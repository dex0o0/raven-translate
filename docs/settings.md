# Persistent settings

The `raven-settings` crate provides a serializable configuration model and
persistent JSON storage for Raven Translate. It is intentionally independent
of the CLI and GUI layers so both can share the same preferences.

## Configuration path

The default path follows the XDG Base Directory convention:

- `XDG_CONFIG_HOME/raven-translate/settings.json` when `XDG_CONFIG_HOME` is set
  to an absolute path.
- Otherwise, `HOME/.config/raven-translate/settings.json`.

The parent directory is created automatically when settings are saved. On Unix,
the newly-created settings file is restricted to owner read/write permissions.

## Stored preferences

`AppSettings` contains the translation engine and language choices, OCR
languages and mode, Argos paths, LibreTranslate endpoint, overlay visibility,
and overlay dimensions. API keys are deliberately excluded. Keep
`RAVEN_LIBRETRANSLATE_API_KEY` in the environment rather than storing it in
the general settings file.

The default values match the current CLI defaults: Argos, English to Persian,
English and Persian OCR, automatic OCR mode, and a 480x160 overlay.

## Rust API

Load the default settings (a missing file returns defaults):

    use raven_settings::AppSettings;

    let mut settings = AppSettings::load_default()?;
    settings.overlay_width = 560;
    settings.overlay_height = 180;
    settings.save_default()?;

For tests or callers that manage their own paths, use `load_from` and `save_to`.

Malformed JSON and invalid values return an `io::Error`; they are not silently
replaced with defaults. Writes use a temporary sibling file followed by a
rename, avoiding partially-written configuration files.

## Graphical editor

Run the settings window from the repository root:

    cargo run -p raven-app --bin raven-config

The editor is organized as four actual YAD notebook tabs: **Translation**,
**OCR**, **Backend**, and **Overlay**. The tab layout keeps unrelated settings
out of the current view, while compact GTK styling reduces the size of the
input controls. Tabs and buttons use plain text, and field-level hover tooltips
are omitted to keep the interface uncluttered.

- Source and target languages are non-editable dropdowns showing language
  names and their language codes. Automatic source detection is offered for
  LibreTranslate; Argos requires an explicit source language.
- English and Persian OCR are separate checkboxes, and the OCR segmentation
  mode is a dropdown.
- The Backend tab contains the Argos model directory, LibreTranslate server
  URL, Python interpreter, and optional external bridge path. They are
  different settings for different engines or execution paths.
- The Overlay tab contains visibility and the independent width/height
  controls. Width and height are distinct values, not duplicate settings.

The language picker offers common language codes and preserves a previously
saved custom code as an `Other` choice. The selected Argos models or remote
LibreTranslate server must still support the chosen language pair.

The Save button writes through `AppSettings::save_default`. Restore defaults
only resets the working form; the configuration file is not changed until Save
is pressed. Changes across every tab are kept in memory until Save is pressed.
Cancel leaves the existing settings intact.

YAD is required at runtime for this editor. In a Wayland session, the notebook
and its plug processes use the X11 backend through XWayland because GTK's
`GtkPlug`/`GtkSocket` embedding is only available on X11. Make sure XWayland is
installed and available. API keys are intentionally not exposed in the form or
written to the settings file; keep them in environment variables.

## CLI integration

The `raven` command loads this file at startup. On a first run, or when the
file does not exist, the defaults above are used. Source and target language
flags are therefore optional unless you want to override the saved values.

Configuration precedence is:

1. Saved settings file.
2. Environment variables for backend paths and the LibreTranslate URL.
3. Explicit command-line options.

The supported environment variables are `RAVEN_ARGOS_DIR`,
`RAVEN_ARGOS_PYTHON`, `RAVEN_ARGOS_BRIDGE`, and
`RAVEN_LIBRETRANSLATE_URL`. The API key is read only from
`RAVEN_LIBRETRANSLATE_API_KEY` and is never persisted.

Use `--save-settings` to save the effective, non-secret preferences after
applying environment and command-line overrides. Without this flag, a
one-time CLI override does not modify the settings file. Use `--overlay`
or `--no-overlay` to override the saved overlay visibility for one run.
