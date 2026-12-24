use std::{
    error::Error,
    io,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
    str,
};

use raven_settings::AppSettings;

const OUTPUT_SEPARATOR: &str = "\u{1f}";
const SETTINGS_FIELD_COUNT: usize = 13;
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
    border-radius: 6px;
    padding: 3px 6px;
    min-height: 24px;
}
button {
    background-image: none;
    background-color: #1b2b41;
    color: #e5edf8;
    border: 1px solid #344d69;
    border-radius: 7px;
    padding: 6px 12px;
    min-height: 28px;
}
button.suggested-action {
    background-image: none;
    background-color: #087e8b;
    color: #ffffff;
}
button:hover {
    background-color: #25415b;
}
notebook tab {
    padding: 8px 14px;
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
        let output = run_settings_notebook(&settings)?;

        match output.status.code() {
            Some(0) => {
                let candidate = match parse_settings_output(&output.stdout) {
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
            Some(1 | 252) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let detail = stderr.trim();
                if detail.is_empty() {
                    return Ok(());
                }
                return Err(io::Error::other(format!(
                    "settings dialog could not open or was closed with diagnostics: {detail}"
                ))
                .into());
            }
            Some(2) => settings = AppSettings::default(),
            Some(code) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                let detail = stderr.trim();
                let message = if detail.is_empty() {
                    format!("settings dialog exited with status {code}")
                } else {
                    format!("settings dialog exited with status {code}: {detail}")
                };
                return Err(io::Error::other(message).into());
            }
            None => {
                return Err(io::Error::other("settings dialog was terminated by a signal").into());
            }
        }
    }
}

fn run_settings_notebook(settings: &AppSettings) -> io::Result<Output> {
    let key = std::process::id().to_string();
    let mut tabs = Vec::with_capacity(4);

    let specifications: [(&str, &str, &[&str], Vec<String>); 4] = [
        (
            "Translation",
            "Choose the translation engine and the languages Raven should work with.",
            &[
                "--field=Translation engine!Select the service that translates recognized text:CB",
                "--field=Source language!Choose the language currently shown on screen:CB",
                "--field=Target language!Choose the language you want to read:CB",
            ],
            vec![
                engine_choices(&settings.translation_engine),
                language_choices(&settings.source_language, true),
                language_choices(&settings.target_language, false),
            ],
        ),
        (
            "OCR",
            "Choose which scripts Tesseract should recognize and how screen text is segmented.",
            &[
                "--field=English!Recognize English text:CHK",
                "--field=Persian!Recognize Persian text:CHK",
                "--field=OCR mode!Auto works well for most mixed screen content:CB",
            ],
            vec![
                if settings
                    .ocr_languages
                    .iter()
                    .any(|value| value == "eng" || value == "en")
                {
                    "TRUE".to_owned()
                } else {
                    "FALSE".to_owned()
                },
                if settings
                    .ocr_languages
                    .iter()
                    .any(|value| value == "fas" || value == "fa")
                {
                    "TRUE".to_owned()
                } else {
                    "FALSE".to_owned()
                },
                ocr_mode_choices(&settings.ocr_mode),
            ],
        ),
        (
            "Backend",
            "Configure the offline Argos paths and the LibreTranslate server. Only the active engine uses its matching backend.",
            &[
                "--field=Argos model folder!Used by the offline engine:DIR",
                "--field=LibreTranslate server URL!Used by the LibreTranslate engine",
                "--field=Python interpreter!Executable used to launch Argos:CE",
                "--field=External bridge script!Optional override; leave blank to use the embedded bridge:FL",
            ],
            vec![
                optional_path(&settings.argos_dir),
                settings.libretranslate_url.clone().unwrap_or_default(),
                settings.argos_python.to_string_lossy().into_owned(),
                optional_path(&settings.argos_bridge),
            ],
        ),
        (
            "Overlay",
            "Control the floating translation window shown after a successful translation.",
            &[
                "--field=Show translation overlay!Display translated text in a floating window:CHK",
                "--field=Overlay width (px)!Width of the floating translation window:NUM",
                "--field=Overlay height (px)!Height of the floating translation window:NUM",
            ],
            vec![
                if settings.show_overlay {
                    "TRUE"
                } else {
                    "FALSE"
                }
                .to_owned(),
                format!("{}!1..4096!1", settings.overlay_width.clamp(1, 4096)),
                format!("{}!1..4096!1", settings.overlay_height.clamp(1, 4096)),
            ],
        ),
    ];

    for (index, (heading, description, fields, values)) in specifications.iter().enumerate() {
        match spawn_form_tab(&key, index + 1, heading, description, fields, values) {
            Ok(child) => tabs.push(child),
            Err(error) => {
                stop_children(&mut tabs);
                return Err(error);
            }
        }
    }

    let mut notebook = Command::new("yad");
    notebook
        // YAD notebooks use GtkPlug/GtkSocket (XEmbed), which is X11-only.
        // On Wayland, force both the notebook and its plugged tabs through XWayland.
        .env("GDK_BACKEND", "x11")
        .arg("--notebook")
        .arg("--center")
        .arg("--width=700")
        .arg("--height=530")
        .arg("--borders=12")
        .arg(format!("--key={key}"))
        .arg("--tab-pos=top")
        .arg("--active-tab=0")
        .arg("--title=Raven Translate · Preferences")
        .arg("--window-icon=preferences-system")
        .arg("--image=preferences-system")
        .arg("--text-align=left")
        .arg("--text-width=62")
        .arg("--text=<span size='x-large' weight='bold' foreground='#67e8f9'>RAVEN</span> <span size='x-large' weight='bold'>TRANSLATE</span>\n<span foreground='#94a3b8'>Settings are grouped by task. Save applies changes from every tab.</span>")
        .arg(format!("--css={DARK_CSS}"))
        .arg("--item-separator=!")
        .arg("--tab=Translation!preferences-desktop-locale!Engine and languages")
        .arg("--tab=OCR!accessories-text-editor!Recognition settings")
        .arg("--tab=Backend!preferences-system!Argos and LibreTranslate")
        .arg("--tab=Overlay!video-display!Floating result window")
        .arg("--buttons-layout=end")
        .arg("--button=Cancel:1")
        .arg("--button=Restore defaults!edit-clear!Reset every tab to factory values:2")
        .arg("--button=Save changes!document-save!Save all preferences:0");

    let mut output = notebook.output().map_err(map_yad_start_error)?;

    if output.status.code() == Some(0) {
        let mut tab_outputs = Vec::with_capacity(tabs.len());
        for child in tabs {
            tab_outputs.push(child.wait_with_output()?.stdout);
        }

        output.stdout = combine_tab_outputs(&tab_outputs).map_err(io::Error::other)?;
    } else {
        stop_children(&mut tabs);
    }

    Ok(output)
}

fn spawn_form_tab(
    key: &str,
    tab_number: usize,
    heading: &str,
    description: &str,
    fields: &[&str],
    values: &[String],
) -> io::Result<Child> {
    if fields.len() != values.len() {
        return Err(io::Error::other("YAD tab fields and defaults do not match"));
    }

    let text = format!(
        "<span weight='bold' size='large' foreground='#67e8f9'>{heading}</span>\n\
         <span foreground='#94a3b8'>{description}</span>"
    );

    let mut command = Command::new("yad");
    command
        .env("GDK_BACKEND", "x11")
        .arg(format!("--plug={key}"))
        .arg(format!("--tabnum={tab_number}"))
        .arg("--form")
        .arg("--no-buttons")
        .arg("--always-print-result")
        .arg("--width=660")
        .arg("--height=420")
        .arg("--borders=18")
        .arg("--columns=1")
        .arg("--align=left")
        .arg("--text-align=left")
        .arg("--text-width=58")
        .arg(format!("--text={text}"))
        .arg(format!("--css={DARK_CSS}"))
        .arg(format!("--separator={OUTPUT_SEPARATOR}"))
        .arg("--item-separator=!");

    for field in fields {
        command.arg(format!("--field={field}"));
    }
    for value in values {
        command.arg(value);
    }

    command
        .stdout(Stdio::piped())
        .spawn()
        .map_err(map_yad_start_error)
}

fn stop_children(children: &mut [Child]) {
    for child in children {
        if child.try_wait().ok().flatten().is_none() {
            let _ = child.kill();
        }
        let _ = child.wait();
    }
}

fn combine_tab_outputs(outputs: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    const TAB_FIELD_COUNTS: [usize; 4] = [3, 3, 4, 3];

    if outputs.len() != TAB_FIELD_COUNTS.len() {
        return Err(format!(
            "Expected {} settings tabs, received {}.",
            TAB_FIELD_COUNTS.len(),
            outputs.len()
        ));
    }

    let mut combined = Vec::new();
    for (output, field_count) in outputs.iter().zip(TAB_FIELD_COUNTS) {
        for value in split_form_output(output, field_count)? {
            combined.extend_from_slice(value.as_bytes());
            combined.extend_from_slice(OUTPUT_SEPARATOR.as_bytes());
        }
    }

    Ok(combined)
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

    let mut choices = vec!["Auto (recommended)", "Block", "Line"];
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

fn parse_settings_output(output: &[u8]) -> Result<AppSettings, String> {
    let values = split_form_output(output, SETTINGS_FIELD_COUNT)?;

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

    let argos_python = values[8].trim();
    if argos_python.is_empty() {
        return Err("Python interpreter cannot be empty.".to_owned());
    }

    Ok(AppSettings {
        translation_engine,
        source_language,
        target_language,
        ocr_languages,
        ocr_mode: parse_ocr_mode(values[5])?,
        argos_dir: parse_optional_path(values[6]),
        libretranslate_url: optional_string(values[7]),
        argos_python: PathBuf::from(argos_python),
        argos_bridge: parse_optional_path(values[9]),
        show_overlay: parse_boolean(values[10])?,
        overlay_width: parse_dimension(values[11], "Overlay width")?,
        overlay_height: parse_dimension(values[12], "Overlay height")?,
    })
}

fn split_form_output<'a>(output: &'a [u8], expected_fields: usize) -> Result<Vec<&'a str>, String> {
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
        let settings = parse_settings_output(&output(&[
            ARGOS_ENGINE_LABEL,
            "English (en)",
            "Persian (fa)",
            "TRUE",
            "TRUE",
            "Auto (recommended)",
            "/opt/argos",
            "http://localhost:5000",
            "/custom/python",
            "/custom/bridge.py",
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
            settings.libretranslate_url.as_deref(),
            Some("http://localhost:5000")
        );
        assert_eq!(settings.argos_python, PathBuf::from("/custom/python"));
        assert_eq!(
            settings.argos_bridge,
            Some(PathBuf::from("/custom/bridge.py"))
        );
        assert_eq!(settings.overlay_width, 640);
        assert_eq!(settings.overlay_height, 240);
        assert!(settings.show_overlay);
    }

    #[test]
    fn combines_notebook_tabs_in_a_stable_field_order() {
        let tabs = vec![
            output(&[ARGOS_ENGINE_LABEL, "English (en)", "Persian (fa)"]),
            output(&["TRUE", "FALSE", "Auto (recommended)"]),
            output(&[
                "/opt/argos",
                "http://localhost:5000",
                "/usr/bin/python3.12",
                "/opt/raven/argos_bridge.py",
            ]),
            output(&["TRUE", "640", "240"]),
        ];

        let combined = combine_tab_outputs(&tabs).unwrap();
        let values = split_form_output(&combined, SETTINGS_FIELD_COUNT).unwrap();

        assert_eq!(values[0], ARGOS_ENGINE_LABEL);
        assert_eq!(values[3], "TRUE");
        assert_eq!(values[6], "/opt/argos");
        assert_eq!(values[8], "/usr/bin/python3.12");
        assert_eq!(values[10], "TRUE");
        assert_eq!(values[12], "240");
    }

    #[test]
    fn rejects_an_empty_python_interpreter_from_backend_tab() {
        let values = [
            ARGOS_ENGINE_LABEL,
            "English (en)",
            "Persian (fa)",
            "TRUE",
            "FALSE",
            "Auto (recommended)",
            "/opt/argos",
            "",
            "",
            "",
            "TRUE",
            "640",
            "240",
        ];

        assert!(parse_settings_output(&output(&values)).is_err());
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
