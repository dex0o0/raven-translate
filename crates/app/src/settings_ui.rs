use std::{
    error::Error,
    io,
    path::PathBuf,
    process::{Command, Output},
    str,
};

use raven_settings::AppSettings;

const OUTPUT_SEPARATOR: &str = "\u{1f}";
const MAIN_FIELD_COUNT: usize = 11;
const ADVANCED_FIELD_COUNT: usize = 2;
const ARGOS_ENGINE_LABEL: &str = "Argos · Offline";
const LIBRETRANSLATE_ENGINE_LABEL: &str = "LibreTranslate · Server";
const AUTO_LANGUAGE_LABEL: &str = "Detect automatically (auto)";

const LANGUAGE_CHOICES: &[(&str, &str)] = &[
    ("English", "en"),
    ("Persian", "fa"),
    ("Arabic", "ar"),
    ("Bengali", "bn"),
    ("Bulgarian", "bg"),
    ("Chinese", "zh"),
    ("Croatian", "hr"),
    ("Czech", "cs"),
    ("Danish", "da"),
    ("Dutch", "nl"),
    ("Finnish", "fi"),
    ("French", "fr"),
    ("German", "de"),
    ("Greek", "el"),
    ("Hebrew", "he"),
    ("Hindi", "hi"),
    ("Hungarian", "hu"),
    ("Indonesian", "id"),
    ("Italian", "it"),
    ("Japanese", "ja"),
    ("Korean", "ko"),
    ("Malay", "ms"),
    ("Norwegian", "no"),
    ("Polish", "pl"),
    ("Portuguese", "pt"),
    ("Romanian", "ro"),
    ("Russian", "ru"),
    ("Serbian", "sr"),
    ("Spanish", "es"),
    ("Swahili", "sw"),
    ("Swedish", "sv"),
    ("Tamil", "ta"),
    ("Thai", "th"),
    ("Turkish", "tr"),
    ("Ukrainian", "uk"),
    ("Urdu", "ur"),
    ("Vietnamese", "vi"),
];

const DARK_CSS: &str = r#"
window {
    background-color: #0b1220;
    color: #e5edf8;
}
label {
    color: #d5e2f2;
}
entry, combobox, spinbutton, textview {
    background-color: #121f31;
    color: #eaf5ff;
    border: 1px solid #31445e;
    border-radius: 8px;
    padding: 7px;
}
button {
    background-image: none;
    background-color: #1b2b41;
    color: #e5edf8;
    border: 1px solid #344d69;
    border-radius: 8px;
    padding: 8px 14px;
}
button.suggested-action {
    background-image: none;
    background-color: #087e8b;
    color: #ffffff;
}
button:hover {
    background-color: #25415b;
}
"#;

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
        let output = run_main_form(&settings)?;

        match output.status.code() {
            Some(0) => {
                let candidate = match parse_main_form_output(
                    &output.stdout,
                    &settings.argos_python,
                    settings.argos_bridge.clone(),
                ) {
                    Ok(settings) => settings,
                    Err(message) => {
                        show_message("--error", "Check your settings", &message);
                        continue;
                    }
                };

                if let Err(message) = validate_settings(&candidate) {
                    show_message("--error", "Check your settings", &message);
                    settings = candidate;
                    continue;
                }

                match candidate.save_default() {
                    Ok(()) => {
                        show_message(
                            "--info",
                            "Settings saved",
                            "Your Raven Translate preferences are ready for the next run.",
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
            Some(3) => {
                match parse_main_form_output(
                    &output.stdout,
                    &settings.argos_python,
                    settings.argos_bridge.clone(),
                ) {
                    Ok(updated) => settings = updated,
                    Err(message) => {
                        show_message("--error", "Check your settings", &message);
                        continue;
                    }
                }

                let advanced = run_advanced_form(&settings)?;
                match advanced.status.code() {
                    Some(0) => match parse_advanced_form_output(&advanced.stdout) {
                        Ok((python, bridge)) => {
                            settings.argos_python = python;
                            settings.argos_bridge = bridge;
                        }
                        Err(message) => {
                            show_message("--error", "Check advanced settings", &message);
                        }
                    },
                    Some(1 | 252) => {}
                    Some(code) => {
                        return Err(io::Error::other(format!(
                            "advanced settings dialog exited with status {code}"
                        ))
                        .into());
                    }
                    None => {
                        return Err(
                            io::Error::other("advanced settings dialog was terminated by a signal")
                                .into(),
                        );
                    }
                }
            }
            Some(code) => {
                return Err(
                    io::Error::other(format!("settings dialog exited with status {code}")).into(),
                );
            }
            None => {
                return Err(io::Error::other("settings dialog was terminated by a signal").into());
            }
        }
    }
}

fn run_main_form(settings: &AppSettings) -> io::Result<Output> {
    let mut command = Command::new("yad");
    command
        .arg("--form")
        .arg("--center")
        .arg("--fixed")
        .arg("--width=880")
        .arg("--height=610")
        .arg("--borders=18")
        .arg("--columns=2")
        .arg("--homogeneous")
        .arg("--align=left")
        .arg("--buttons-layout=end")
        .arg("--always-print-result")
        .arg("--title=Raven Translate · Preferences")
        .arg("--window-icon=preferences-system")
        .arg("--image=preferences-system")
        .arg("--text-align=left")
        .arg("--text-width=76")
        .arg("--text=<span size='x-large' weight='bold' foreground='#67e8f9'>RAVEN</span> <span size='x-large' weight='bold'>TRANSLATE</span>\n<span foreground='#94a3b8'>Make the translation workspace yours. Changes are applied when you save.</span>")
        .arg(format!("--css={DARK_CSS}"))
        .arg(format!("--separator={OUTPUT_SEPARATOR}"))
        .arg("--item-separator=!")
        .arg("--button=Cancel:1")
        .arg("--button=Advanced…!preferences-other!Python and bridge paths:3")
        .arg("--button=Restore defaults!edit-clear!Reset the form to factory values:2")
        .arg("--button=Save changes!document-save!Save preferences for Raven Translate:0")
        .arg("--field=01 · Translation engine!Choose the service that will translate recognized text:CB")
        .arg("--field=Source language!Choose the language currently shown on screen:CB")
        .arg("--field=Target language!Choose the language you want to read:CB")
        .arg("--field=02 · OCR / English!Recognize English text:CHK")
        .arg("--field=OCR / Persian!Recognize Persian text:CHK")
        .arg("--field=OCR mode!Auto is recommended for mixed screen content:CB")
        .arg("--field=03 · Argos model folder!Used only by the offline Argos engine:DIR")
        .arg("--field=LibreTranslate server URL!Used only by the LibreTranslate engine; environment variables can override it")
        .arg("--field=04 · Show translation overlay!Display translated text in a floating window:CHK")
        .arg("--field=Overlay width (px)!Width of the floating translation window:NUM")
        .arg("--field=Overlay height (px)!Height of the floating translation window:NUM")
        .arg(engine_choices(&settings.translation_engine))
        .arg(language_choices(&settings.source_language, true))
        .arg(language_choices(&settings.target_language, false))
        .arg(if settings.ocr_languages.iter().any(|value| value == "eng" || value == "en") {
            "TRUE"
        } else {
            "FALSE"
        })
        .arg(if settings.ocr_languages.iter().any(|value| value == "fas" || value == "fa") {
            "TRUE"
        } else {
            "FALSE"
        })
        .arg(ocr_mode_choices(&settings.ocr_mode))
        .arg(optional_path(&settings.argos_dir))
        .arg(settings.libretranslate_url.as_deref().unwrap_or_default())
        .arg(if settings.show_overlay { "TRUE" } else { "FALSE" })
        .arg(format!("{}!1..4096!1", settings.overlay_width.clamp(1, 4096)))
        .arg(format!("{}!1..4096!1", settings.overlay_height.clamp(1, 4096)));

    command.output().map_err(map_yad_start_error)
}

fn run_advanced_form(settings: &AppSettings) -> io::Result<Output> {
    Command::new("yad")
        .arg("--form")
        .arg("--center")
        .arg("--width=680")
        .arg("--borders=18")
        .arg("--title=Raven Translate · Advanced Argos")
        .arg("--window-icon=preferences-other")
        .arg("--image=preferences-other")
        .arg("--text=<span weight='bold' size='large'>Advanced Argos settings</span>\n<span foreground='#94a3b8'>Most users can leave these values unchanged. The embedded bridge and python3 work out of the box.</span>")
        .arg(format!("--css={DARK_CSS}"))
        .arg(format!("--separator={OUTPUT_SEPARATOR}"))
        .arg("--button=Back:1")
        .arg("--button=Apply:0")
        .arg("--field=Python interpreter!Executable used to launch Argos:CE")
        .arg("--field=External bridge script!Optional override; leave blank to use the embedded bridge:FL")
        .arg(&settings.argos_python)
        .arg(optional_path(&settings.argos_bridge))
        .output()
        .map_err(map_yad_start_error)
}

fn map_yad_start_error(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::NotFound {
        io::Error::new(
            io::ErrorKind::NotFound,
            "YAD is required for the settings window. Install the 'yad' package and try again.",
        )
    } else {
        error
    }
}

fn engine_choices(selected: &str) -> String {
    if selected == "libretranslate" {
        format!("^{LIBRETRANSLATE_ENGINE_LABEL}!{ARGOS_ENGINE_LABEL}")
    } else {
        format!("^{ARGOS_ENGINE_LABEL}!{LIBRETRANSLATE_ENGINE_LABEL}")
    }
}

fn language_choices(selected: &str, allow_auto: bool) -> String {
    let selected = language_label(selected);
    let mut choices = Vec::new();

    if allow_auto {
        choices.push(AUTO_LANGUAGE_LABEL.to_owned());
    }
    choices.extend(
        LANGUAGE_CHOICES
            .iter()
            .map(|(name, code)| format!("{name} ({code})")),
    );

    choices.retain(|choice| choice != &selected);
    choices.insert(0, selected.clone());

    format!("^{}", choices.join("!"))
}

fn language_label(code: &str) -> String {
    let normalized = normalize_language_code(code);

    if normalized == "auto" {
        return AUTO_LANGUAGE_LABEL.to_owned();
    }

    LANGUAGE_CHOICES
        .iter()
        .find(|(_, candidate)| candidate.eq_ignore_ascii_case(&normalized))
        .map(|(name, language_code)| format!("{name} ({language_code})"))
        .unwrap_or_else(|| format!("Other ({normalized})"))
}

fn normalize_language_code(code: &str) -> String {
    match code.trim().to_ascii_lowercase().as_str() {
        "eng" => "en".to_owned(),
        "fas" => "fa".to_owned(),
        _ => code.trim().to_owned(),
    }
}

fn parse_language_selection(value: &str) -> Result<String, String> {
    if value.trim() == AUTO_LANGUAGE_LABEL {
        return Ok("auto".to_owned());
    }

    let (_, code) = value
        .trim()
        .rsplit_once('(')
        .ok_or_else(|| format!("Choose a language from the list (received '{value}')."))?;
    let code = code
        .strip_suffix(')')
        .ok_or_else(|| format!("Invalid language choice '{value}'.",))?
        .trim();

    if code.is_empty() {
        return Err("Language code cannot be empty.".to_owned());
    }

    Ok(code.to_owned())
}

fn ocr_mode_choices(selected: &str) -> String {
    let selected = match selected {
        "block" => "Block",
        "line" => "Line",
        _ => "Auto (recommended)",
    };

    let mut choices = vec![
        "Auto (recommended)",
        "Block",
        "Line",
    ];
    choices.retain(|choice| *choice != selected);
    choices.insert(0, selected);

    format!("^{}", choices.join("!"))
}

fn parse_engine_choice(value: &str) -> Result<String, String> {
    match value.trim() {
        ARGOS_ENGINE_LABEL => Ok("argos".to_owned()),
        LIBRETRANSLATE_ENGINE_LABEL => Ok("libretranslate".to_owned()),
        _ => Err("Choose Argos or LibreTranslate from the engine list.".to_owned()),
    }
}

fn parse_ocr_mode(value: &str) -> Result<String, String> {
    match value.trim() {
        "Auto (recommended)" => Ok("auto".to_owned()),
        "Block" => Ok("block".to_owned()),
        "Line" => Ok("line".to_owned()),
        _ => Err("Choose Auto, Block, or Line as the OCR mode.".to_owned()),
    }
}

fn optional_path(path: &Option<PathBuf>) -> String {
    path.as_ref()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn parse_main_form_output(
    output: &[u8],
    argos_python: &PathBuf,
    argos_bridge: Option<PathBuf>,
) -> Result<AppSettings, String> {
    let values = split_form_output(output, MAIN_FIELD_COUNT)?;

    let translation_engine = parse_engine_choice(values[0])?;
    let source_language = parse_language_selection(values[1])?;
    let target_language = parse_language_selection(values[2])?;
    let mut ocr_languages = Vec::new();

    if parse_boolean(values[3])? {
        ocr_languages.push("eng".to_owned());
    }
    if parse_boolean(values[4])? {
        ocr_languages.push("fas".to_owned());
    }

    if ocr_languages.is_empty() {
        return Err("Select at least one OCR language: English, Persian, or both.".to_owned());
    }

    Ok(AppSettings {
        translation_engine,
        source_language,
        target_language,
        ocr_languages,
        ocr_mode: parse_ocr_mode(values[5])?,
        argos_dir: parse_optional_path(values[6]),
        argos_python: argos_python.clone(),
        argos_bridge,
        libretranslate_url: optional_string(values[7]),
        show_overlay: parse_boolean(values[8])?,
        overlay_width: parse_dimension(values[9], "Overlay width")?,
        overlay_height: parse_dimension(values[10], "Overlay height")?,
    })
}

fn parse_advanced_form_output(output: &[u8]) -> Result<(PathBuf, Option<PathBuf>), String> {
    let values = split_form_output(output, ADVANCED_FIELD_COUNT)?;
    let python = values[0].trim();

    if python.is_empty() {
        return Err("Python interpreter cannot be empty.".to_owned());
    }

    Ok((
        PathBuf::from(python),
        parse_optional_path(values[1]),
    ))
}

fn split_form_output<'a>(
    output: &'a [u8],
    expected_fields: usize,
) -> Result<Vec<&'a str>, String> {
    let output = str::from_utf8(output)
        .map_err(|_| "The settings dialog returned invalid text.".to_owned())?;
    let output = output.trim_end_matches(['\r', '\n']);
    let mut values = output.split(OUTPUT_SEPARATOR).collect::<Vec<_>>();

    // YAD appends the configured separator after the final field.
    if values.last() == Some(&"") {
        values.pop();
    }

    if values.len() != expected_fields {
        return Err(format!(
            "Expected {expected_fields} values from the settings dialog, received {}.",
            values.len()
        ));
    }

    Ok(values)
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
        _ => Err("The selected option must be enabled or disabled.".to_owned()),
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
        return Err("Target language cannot be set to automatic detection.".to_owned());
    }

    if settings.translation_engine == "argos"
        && settings.source_language.eq_ignore_ascii_case("auto")
    {
        return Err("Argos does not support automatic source-language detection.".to_owned());
    }

    if !matches!(settings.ocr_mode.as_str(), "auto" | "block" | "line") {
        return Err("Choose Auto, Block, or Line as the OCR mode.".to_owned());
    }

    if settings.ocr_languages.is_empty()
        || settings
            .ocr_languages
            .iter()
            .any(|language| !matches!(language.as_str(), "eng" | "fas"))
    {
        return Err("Choose English, Persian, or both as OCR languages.".to_owned());
    }

    if !(1..=4096).contains(&settings.overlay_width)
        || !(1..=4096).contains(&settings.overlay_height)
    {
        return Err("Overlay width and height must each be between 1 and 4096 pixels.".to_owned());
    }

    Ok(())
}

fn show_message(kind: &str, title: &str, message: &str) {
    let _ = Command::new("yad")
        .arg(kind)
        .arg("--center")
        .arg("--window-icon=preferences-system")
        .arg(format!("--title={title}"))
        .arg(format!("--text={message}"))
        .arg("--button=Close:0")
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(values: &[&str]) -> Vec<u8> {
        format!("{}{OUTPUT_SEPARATOR}", values.join(OUTPUT_SEPARATOR)).into_bytes()
    }

    #[test]
    fn language_fields_are_non_editable_choices() {
        let source = language_choices("fa", true);
        let target = language_choices("en", false);

        assert!(source.starts_with("^Persian (fa)!"));
        assert!(source.contains(AUTO_LANGUAGE_LABEL));
        assert!(target.starts_with("^English (en)!"));
        assert!(!target.contains(AUTO_LANGUAGE_LABEL));
    }

    #[test]
    fn preserves_unknown_saved_language_as_a_selectable_choice() {
        let choices = language_choices("pt-BR", false);

        assert!(choices.starts_with("^Other (pt-BR)!"));
        assert_eq!(parse_language_selection("Other (pt-BR)").unwrap(), "pt-BR");
    }

    #[test]
    fn normalizes_tesseract_language_aliases_for_translation_choices() {
        assert_eq!(language_label("eng"), "English (en)");
        assert_eq!(language_label("fas"), "Persian (fa)");
    }

    #[test]
    fn parses_main_form_with_language_choices_and_ocr_toggles() {
        let settings = parse_main_form_output(&output(&[
            ARGOS_ENGINE_LABEL,
            "English (en)",
            "Persian (fa)",
            "TRUE",
            "TRUE",
            "Auto (recommended)",
            "/opt/argos",
            "",
            "TRUE",
            "640",
            "240",
        ]), &PathBuf::from("/custom/python"), Some(PathBuf::from("/custom/bridge.py")))
        .unwrap();

        assert_eq!(settings.translation_engine, "argos");
        assert_eq!(settings.source_language, "en");
        assert_eq!(settings.target_language, "fa");
        assert_eq!(settings.ocr_languages, ["eng", "fas"]);
        assert_eq!(settings.argos_dir, Some(PathBuf::from("/opt/argos")));
        assert_eq!(settings.overlay_width, 640);
        assert_eq!(settings.overlay_height, 240);
        assert!(settings.show_overlay);
        assert_eq!(settings.libretranslate_url, None);
    }

    #[test]
    fn parses_advanced_settings_separately() {
        let (python, bridge) = parse_advanced_form_output(&output(&[
            "/usr/bin/python3.12",
            "/opt/raven/argos_bridge.py",
        ]))
        .unwrap();

        assert_eq!(python, PathBuf::from("/usr/bin/python3.12"));
        assert_eq!(
            bridge,
            Some(PathBuf::from("/opt/raven/argos_bridge.py"))
        );
    }

    #[test]
    fn accepts_auto_source_only_for_libretranslate() {
        let settings = AppSettings {
            translation_engine: "libretranslate".to_owned(),
            source_language: "auto".to_owned(),
            ..AppSettings::default()
        };

        assert!(validate_settings(&settings).is_ok());

        let settings = AppSettings {
            translation_engine: "argos".to_owned(),
            source_language: "auto".to_owned(),
            ..AppSettings::default()
        };

        assert!(validate_settings(&settings).is_err());
    }

    #[test]
    fn rejects_auto_target_and_empty_ocr_selection() {
        let settings = AppSettings {
            target_language: "auto".to_owned(),
            ..AppSettings::default()
        };
        assert!(validate_settings(&settings).is_err());

        let settings = AppSettings {
            ocr_languages: Vec::new(),
            ..AppSettings::default()
        };
        assert!(validate_settings(&settings).is_err());
    }

    #[test]
    fn rejects_out_of_range_overlay_dimensions() {
        let settings = AppSettings {
            overlay_width: 4097,
            ..AppSettings::default()
        };
        assert!(validate_settings(&settings).is_err());
    }
}
