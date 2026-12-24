use std::{
    error::Error,
    io,
    path::PathBuf,
    process::{Command, Output},
    str,
};

use raven_settings::AppSettings;

const OUTPUT_SEPARATOR: &str = "\u{1f}";
const FIELD_COUNT: usize = 12;

fn main() {
    if let Err(error) = run() {
        eprintln!("raven-config: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut settings = match AppSettings::load_default() {
        Ok(settings) => settings,
        Err(error) => {
            show_message(
                "--error",
                "Could not load saved settings",
                &format!(
                    "The current settings file could not be loaded: {error}\n\
                     The editor will open with defaults. Saving will replace the invalid file."
                ),
            );
            AppSettings::default()
        }
    };

    loop {
        let output = run_form(&settings)?;

        match output.status.code() {
            Some(0) => {
                let candidate = match parse_form_output(&output.stdout) {
                    Ok(settings) => settings,
                    Err(message) => {
                        show_message("--error", "Invalid settings", &message);
                        continue;
                    }
                };

                if let Err(message) = validate_settings(&candidate) {
                    show_message("--error", "Invalid settings", &message);
                    settings = candidate;
                    continue;
                }

                match candidate.save_default() {
                    Ok(()) => {
                        show_message(
                            "--info",
                            "Settings saved",
                            "Raven Translate settings were saved successfully.",
                        );
                        return Ok(());
                    }
                    Err(error) => {
                        show_message("--error", "Could not save settings", &error.to_string());
                        settings = candidate;
                    }
                }
            }
            Some(1 | 252) => return Ok(()),
            Some(2) => settings = AppSettings::default(),
            Some(code) => {
                return Err(io::Error::other(format!(
                    "settings dialog exited with status {code}"
                ))
                .into());
            }
            None => {
                return Err(io::Error::other("settings dialog was terminated by a signal").into());
            }
        }
    }
}

fn run_form(settings: &AppSettings) -> io::Result<Output> {
    let mut command = Command::new("yad");
    command
        .arg("--form")
        .arg("--center")
        .arg("--width=640")
        .arg("--title=Raven Translate Settings")
        .arg("--text=Configure translation, OCR, backend paths, and the on-screen overlay. API keys are read from environment variables and are not stored here.")
        .arg(format!("--separator={OUTPUT_SEPARATOR}"))
        .arg("--item-separator=!")
        .arg("--button=Cancel:1")
        .arg("--button=Restore defaults:2")
        .arg("--button=Save:0")
        .arg("--field=Translation engine:CB")
        .arg("--field=Source language")
        .arg("--field=Target language")
        .arg("--field=OCR languages (joined with +)")
        .arg("--field=OCR mode:CB")
        .arg("--field=Argos data directory:CDIR")
        .arg("--field=Python interpreter")
        .arg("--field=Argos bridge script:SFL")
        .arg("--field=LibreTranslate URL")
        .arg("--field=Show translation overlay:CHK")
        .arg("--field=Overlay width:NUM")
        .arg("--field=Overlay height:NUM")
        .arg(engine_choices(&settings.translation_engine))
        .arg(&settings.source_language)
        .arg(&settings.target_language)
        .arg(settings.ocr_languages.join("+"))
        .arg(ocr_mode_choices(&settings.ocr_mode))
        .arg(optional_path(&settings.argos_dir))
        .arg(&settings.argos_python)
        .arg(optional_path(&settings.argos_bridge))
        .arg(settings.libretranslate_url.as_deref().unwrap_or_default())
        .arg(if settings.show_overlay { "TRUE" } else { "FALSE" })
        .arg(format!("{}!1..4096!1", settings.overlay_width))
        .arg(format!("{}!1..4096!1", settings.overlay_height));

    command.output().map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                "YAD is required for the settings window. Install the 'yad' package and try again.",
            )
        } else {
            error
        }
    })
}

fn engine_choices(selected: &str) -> &'static str {
    match selected {
        "libretranslate" => "^libretranslate!argos",
        _ => "^argos!libretranslate",
    }
}

fn ocr_mode_choices(selected: &str) -> &'static str {
    match selected {
        "block" => "^block!auto!line",
        "line" => "^line!auto!block",
        _ => "^auto!block!line",
    }
}

fn optional_path(path: &Option<PathBuf>) -> String {
    path.as_ref()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn parse_form_output(output: &[u8]) -> Result<AppSettings, String> {
    let output = str::from_utf8(output)
        .map_err(|_| "The settings dialog returned invalid text.".to_owned())?;
    let output = output.trim_end_matches(['\r', '\n']);
    let mut values = output.split(OUTPUT_SEPARATOR).collect::<Vec<_>>();

    // YAD appends the configured separator after the final field.
    if values.last() == Some(&"") {
        values.pop();
    }

    if values.len() != FIELD_COUNT {
        return Err(format!(
            "Expected {FIELD_COUNT} values from the settings dialog, received {}.",
            values.len()
        ));
    }

    let overlay_width = parse_dimension(values[10], "Overlay width")?;
    let overlay_height = parse_dimension(values[11], "Overlay height")?;

    Ok(AppSettings {
        translation_engine: values[0].trim().to_owned(),
        source_language: values[1].trim().to_owned(),
        target_language: values[2].trim().to_owned(),
        ocr_languages: parse_ocr_languages(values[3])?,
        ocr_mode: values[4].trim().to_owned(),
        argos_dir: parse_optional_path(values[5]),
        argos_python: {
            let value = values[6].trim();
            if value.is_empty() {
                PathBuf::from("python3")
            } else {
                PathBuf::from(value)
            }
        },
        argos_bridge: parse_optional_path(values[7]),
        libretranslate_url: optional_string(values[8]),
        show_overlay: parse_boolean(values[9])?,
        overlay_width,
        overlay_height,
    })
}

fn parse_ocr_languages(value: &str) -> Result<Vec<String>, String> {
    let mut languages = Vec::new();

    for part in value.split('+') {
        let language = match part.trim().to_ascii_lowercase().as_str() {
            "en" | "eng" => "eng",
            "fa" | "fas" => "fas",
            other => {
                return Err(format!(
                    "Unsupported OCR language '{other}'. The current OCR backend supports eng and fas."
                ));
            }
        };

        if !languages.iter().any(|existing| existing == language) {
            languages.push(language.to_owned());
        }
    }

    if languages.is_empty() {
        return Err("Choose at least one OCR language.".to_owned());
    }

    Ok(languages)
}

fn parse_dimension(value: &str, label: &str) -> Result<u32, String> {
    let dimension = value
        .trim()
        .parse::<u32>()
        .map_err(|_| format!("{label} must be a whole number between 1 and 4096."))?;

    if !(1..=4096).contains(&dimension) {
        return Err(format!("{label} must be between 1 and 4096."));
    }

    Ok(dimension)
}

fn parse_boolean(value: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        _ => Err("The overlay setting must be enabled or disabled.".to_owned()),
    }
}

fn parse_optional_path(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    if value.is_empty() || value == "(None)" {
        None
    } else {
        Some(PathBuf::from(value))
    }
}

fn optional_string(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn validate_settings(settings: &AppSettings) -> Result<(), String> {
    if !matches!(
        settings.translation_engine.as_str(),
        "argos" | "libretranslate"
    ) {
        return Err("Choose Argos or LibreTranslate as the translation engine.".to_owned());
    }

    if settings.source_language.trim().is_empty() {
        return Err("Source language cannot be empty.".to_owned());
    }

    if settings.target_language.trim().is_empty() {
        return Err("Target language cannot be empty.".to_owned());
    }

    if settings.target_language.eq_ignore_ascii_case("auto") {
        return Err("Target language cannot be 'auto'.".to_owned());
    }

    if settings.translation_engine == "argos"
        && settings.source_language.eq_ignore_ascii_case("auto")
    {
        return Err("Argos does not support automatic source-language detection.".to_owned());
    }

    if !matches!(settings.ocr_mode.as_str(), "auto" | "block" | "line") {
        return Err("Choose auto, block, or line as the OCR mode.".to_owned());
    }

    if settings.overlay_width == 0 || settings.overlay_height == 0 {
        return Err("Overlay dimensions must be greater than zero.".to_owned());
    }

    Ok(())
}

fn show_message(kind: &str, title: &str, message: &str) {
    let _ = Command::new("yad")
        .arg(kind)
        .arg("--center")
        .arg(format!("--title={title}"))
        .arg(format!("--text={message}"))
        .arg("--button=Close:0")
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(values: [&str; FIELD_COUNT]) -> Vec<u8> {
        format!("{}{OUTPUT_SEPARATOR}", values.join(OUTPUT_SEPARATOR)).into_bytes()
    }

    #[test]
    fn parses_saved_settings_from_form_output() {
        let settings = parse_form_output(&output([
            "argos",
            "en",
            "fa",
            "eng+fas+eng",
            "auto",
            "/opt/argos",
            "python3",
            "/opt/argos/bridge.py",
            "",
            "TRUE",
            "640",
            "240",
        ]))
        .unwrap();

        assert_eq!(settings.translation_engine, "argos");
        assert_eq!(settings.source_language, "en");
        assert_eq!(settings.target_language, "fa");
        assert_eq!(settings.ocr_languages, ["eng", "fas"]);
        assert_eq!(settings.argos_dir, Some(PathBuf::from("/opt/argos")));
        assert_eq!(
            settings.argos_bridge,
            Some(PathBuf::from("/opt/argos/bridge.py"))
        );
        assert_eq!(settings.overlay_width, 640);
        assert_eq!(settings.overlay_height, 240);
        assert!(settings.show_overlay);
        assert_eq!(settings.libretranslate_url, None);
    }

    #[test]
    fn accepts_auto_source_for_libretranslate() {
        let mut settings = AppSettings {
            translation_engine: "libretranslate".to_owned(),
            source_language: "auto".to_owned(),
            ..AppSettings::default()
        };

        assert!(validate_settings(&settings).is_ok());
        settings.target_language = "auto".to_owned();
        assert!(validate_settings(&settings).is_err());
    }

    #[test]
    fn rejects_auto_source_for_argos() {
        let settings = AppSettings {
            source_language: "auto".to_owned(),
            ..AppSettings::default()
        };

        assert!(validate_settings(&settings).is_err());
    }

    #[test]
    fn rejects_unsupported_ocr_languages_and_deduplicates_aliases() {
        assert_eq!(
            parse_ocr_languages("en+fas+eng").unwrap(),
            ["eng", "fas"]
        );
        assert!(parse_ocr_languages("eng+deu").is_err());
        assert!(parse_ocr_languages("").is_err());
    }

    #[test]
    fn rejects_malformed_or_out_of_range_dimensions() {
        assert!(parse_dimension("0", "Overlay width").is_err());
        assert!(parse_dimension("4097", "Overlay height").is_err());
        assert!(parse_dimension("wide", "Overlay width").is_err());
    }
}
