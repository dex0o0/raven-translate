# Persistent settings

The raven-settings crate provides a serializable configuration model and
persistent JSON storage for Raven Translate. It is intentionally independent
of the CLI and GUI layers so both can share the same preferences.

## Configuration path

The default path follows the XDG Base Directory convention:

- XDG_CONFIG_HOME/raven-translate/settings.json when XDG_CONFIG_HOME is set
  to an absolute path.
- Otherwise, HOME/.config/raven-translate/settings.json.

The parent directory is created automatically when settings are saved. On Unix,
the newly-created settings file is restricted to owner read/write permissions.

## Stored preferences

AppSettings contains the translation engine and language choices, OCR
languages and mode, Argos paths, LibreTranslate endpoint, overlay visibility,
and overlay dimensions. API keys are deliberately excluded. Keep
RAVEN_LIBRETRANSLATE_API_KEY in the environment rather than storing it in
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

For tests or callers that manage their own paths, use load_from and save_to.

Malformed JSON and invalid values return an io::Error; they are not silently
replaced with defaults. Writes use a temporary sibling file followed by a
rename, avoiding partially-written configuration files.
