use std::{
    env,
    error::Error,
    fmt,
    path::{Path, PathBuf},
    process::Command,
};

use raven_core::{
    ArgosEngine, Language, LibreTranslateEngine, OcrLanguage, PageSegmentationMode,
    RegionTranslationRequest, TranslationEngine, translate_region,
};
use raven_overlay::{OverlayConfig, show_overlay_with_config};
use raven_settings::AppSettings;

const ARGOS_BRIDGE_SCRIPT: &str = include_str!("../../translation/python/argos_bridge.py");

const HELP: &str = "\
Raven Translate

USAGE:
    raven-translate [OPTIONS]

OPTIONS:
    --source-language <LANG>   Source language (default from settings: en)
    --target-language <LANG>   Target language (default from settings: fa)
    --engine <NAME>             Translation backend (default from settings: argos)
    --ocr-languages <LIST>      Tesseract languages joined by '+': eng, fas (default from settings: eng+fas)
    --ocr-mode <MODE>           OCR segmentation: auto, block, or line (default from settings: auto)
    --argos-dir <PATH>          Argos data root; may also be set with RAVEN_ARGOS_DIR
    --argos-python <PATH>       Python interpreter (default from settings: python3)
    --argos-bridge <PATH>       Use an external bridge script instead of the embedded script
    --libretranslate-url <URL>  LibreTranslate server base URL
    --overlay-width <PX>        Overlay width in pixels (default from settings: 480)
    --overlay-height <PX>       Overlay height in pixels (default from settings: 160)
    --overlay                   Show the overlay, even when disabled in settings
    --no-overlay                Print the result without opening the GTK4 overlay window
    --save-settings             Save the effective non-secret settings
    -h, --help                  Print this help

ENVIRONMENT:
    RAVEN_ARGOS_DIR
    RAVEN_ARGOS_PYTHON
    RAVEN_ARGOS_BRIDGE
    RAVEN_LIBRETRANSLATE_URL
    RAVEN_LIBRETRANSLATE_API_KEY
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EngineChoice {
    Argos,
    LibreTranslate,
}

#[derive(Debug)]
struct Options {
    source_language: Language,
    target_language: Language,
    ocr_languages: Vec<OcrLanguage>,
    ocr_mode: PageSegmentationMode,
    engine: EngineChoice,
    argos_dir: Option<PathBuf>,
    argos_python: PathBuf,
    argos_bridge: Option<PathBuf>,
    libretranslate_url: Option<String>,
    libretranslate_api_key: Option<String>,
    show_overlay: bool,
    overlay_width: u32,
    overlay_height: u32,
    save_settings: bool,
}

#[derive(Debug, Default)]
struct EnvironmentOverrides {
    argos_dir: Option<PathBuf>,
    argos_python: Option<PathBuf>,
    argos_bridge: Option<PathBuf>,
    libretranslate_url: Option<String>,
    libretranslate_api_key: Option<String>,
}

impl EnvironmentOverrides {
    fn from_process_env() -> Self {
        Self {
            argos_dir: env::var_os("RAVEN_ARGOS_DIR").map(PathBuf::from),
            argos_python: env::var_os("RAVEN_ARGOS_PYTHON").map(PathBuf::from),
            argos_bridge: env::var_os("RAVEN_ARGOS_BRIDGE").map(PathBuf::from),
            libretranslate_url: env::var("RAVEN_LIBRETRANSLATE_URL").ok(),
            libretranslate_api_key: env::var("RAVEN_LIBRETRANSLATE_API_KEY").ok(),
        }
    }
}

/// Loads the same persisted settings file edited by the raven-config GUI,
/// then applies environment variables and explicit CLI arguments in order.
fn load_options_from_path(
    args: &[String],
    settings_path: impl AsRef<Path>,
    environment: EnvironmentOverrides,
) -> Result<Options, Box<dyn Error>> {
    let settings = AppSettings::load_from(settings_path)?;
    Ok(Options::parse_with_settings(args, settings, environment)?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliError(String);

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for CliError {}

impl Options {
    #[cfg(test)]
    fn parse(args: &[String]) -> Result<Self, CliError> {
        Self::parse_with_settings(
            args,
            AppSettings::default(),
            EnvironmentOverrides::default(),
        )
    }

    fn parse_with_settings(
        args: &[String],
        settings: AppSettings,
        environment: EnvironmentOverrides,
    ) -> Result<Self, CliError> {
        let mut source_language = parse_language(&settings.source_language, true)?;
        let mut target_language = parse_language(&settings.target_language, false)?;
        let mut ocr_languages = parse_ocr_languages(&settings.ocr_languages.join("+"))?;
        let mut ocr_mode = parse_ocr_mode(&settings.ocr_mode)?;
        let mut engine = match settings.translation_engine.as_str() {
            "argos" => EngineChoice::Argos,
            "libretranslate" => EngineChoice::LibreTranslate,
            value => {
                return Err(CliError(format!(
                    "unsupported engine '{value}' in saved settings; expected argos or libretranslate"
                )));
            }
        };
        let mut argos_dir = environment.argos_dir.or(settings.argos_dir);
        let mut argos_python = environment.argos_python.unwrap_or(settings.argos_python);
        let mut argos_bridge = environment.argos_bridge.or(settings.argos_bridge);
        let mut libretranslate_url = environment
            .libretranslate_url
            .or(settings.libretranslate_url);
        let libretranslate_api_key = environment.libretranslate_api_key;
        let mut show_overlay = settings.show_overlay;
        let mut overlay_width = settings.overlay_width;
        let mut overlay_height = settings.overlay_height;
        let mut save_settings = false;

        let mut index = 0;
        while index < args.len() {
            let flag = args[index].as_str();
            index += 1;

            match flag {
                "--source-language" => {
                    source_language = parse_language(take_value(args, &mut index, flag)?, true)?;
                }
                "--target-language" => {
                    target_language = parse_language(take_value(args, &mut index, flag)?, false)?;
                }
                "--ocr-languages" => {
                    ocr_languages = parse_ocr_languages(take_value(args, &mut index, flag)?)?;
                }
                "--ocr-mode" => {
                    ocr_mode = parse_ocr_mode(take_value(args, &mut index, flag)?)?;
                }
                "--engine" => {
                    engine = match take_value(args, &mut index, flag)? {
                        "argos" => EngineChoice::Argos,
                        "libretranslate" => EngineChoice::LibreTranslate,
                        value => {
                            return Err(CliError(format!(
                                "unsupported engine '{value}'; expected argos or libretranslate"
                            )));
                        }
                    };
                }
                "--argos-dir" => {
                    argos_dir = Some(PathBuf::from(take_value(args, &mut index, flag)?));
                }
                "--argos-python" => {
                    argos_python = PathBuf::from(take_value(args, &mut index, flag)?);
                }
                "--argos-bridge" => {
                    argos_bridge = Some(PathBuf::from(take_value(args, &mut index, flag)?));
                }
                "--libretranslate-url" => {
                    libretranslate_url = Some(take_value(args, &mut index, flag)?.to_owned());
                }
                "--overlay-width" => {
                    overlay_width = parse_dimension(take_value(args, &mut index, flag)?, flag)?;
                }
                "--overlay-height" => {
                    overlay_height = parse_dimension(take_value(args, &mut index, flag)?, flag)?;
                }
                "--overlay" => show_overlay = true,
                "--no-overlay" => show_overlay = false,
                "--save-settings" => save_settings = true,
                "-h" | "--help" => {
                    return Err(CliError("help requested".to_owned()));
                }
                value => return Err(CliError(format!("unknown option '{value}'"))),
            }
        }

        if engine == EngineChoice::Argos && source_language == Language::Auto {
            return Err(CliError(
                "Argos requires an explicit --source-language; 'auto' is not supported".into(),
            ));
        }

        Ok(Self {
            source_language,
            target_language,
            ocr_languages,
            ocr_mode,
            engine,
            argos_dir,
            argos_python,
            argos_bridge,
            libretranslate_url,
            libretranslate_api_key,
            show_overlay,
            overlay_width,
            overlay_height,
            save_settings,
        })
    }
}

impl Options {
    fn to_app_settings(&self) -> AppSettings {
        AppSettings {
            translation_engine: match self.engine {
                EngineChoice::Argos => "argos",
                EngineChoice::LibreTranslate => "libretranslate",
            }
            .to_owned(),
            source_language: language_code(&self.source_language),
            target_language: language_code(&self.target_language),
            ocr_languages: self
                .ocr_languages
                .iter()
                .map(|language| match language {
                    OcrLanguage::English => "eng".to_owned(),
                    OcrLanguage::Persian => "fas".to_owned(),
                })
                .collect(),
            ocr_mode: match self.ocr_mode {
                PageSegmentationMode::Auto => "auto",
                PageSegmentationMode::SingleBlock => "block",
                PageSegmentationMode::SingleLine => "line",
            }
            .to_owned(),
            argos_dir: self.argos_dir.clone(),
            argos_python: self.argos_python.clone(),
            argos_bridge: self.argos_bridge.clone(),
            libretranslate_url: self.libretranslate_url.clone(),
            overlay_width: self.overlay_width,
            overlay_height: self.overlay_height,
            show_overlay: self.show_overlay,
        }
    }
}

fn language_code(language: &Language) -> String {
    match language {
        Language::English => "en".to_owned(),
        Language::Persian => "fa".to_owned(),
        Language::Auto => "auto".to_owned(),
        Language::Other(code) => code.clone(),
    }
}

fn take_value<'a>(args: &'a [String], index: &mut usize, flag: &str) -> Result<&'a str, CliError> {
    let value = args
        .get(*index)
        .ok_or_else(|| CliError(format!("missing value for {flag}")))?;
    *index += 1;
    Ok(value)
}

fn parse_language(value: &str, allow_auto: bool) -> Result<Language, CliError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(CliError("language code cannot be empty".into()));
    }

    match value.to_ascii_lowercase().as_str() {
        "auto" if allow_auto => Ok(Language::Auto),
        "auto" => Err(CliError(
            "target language cannot be 'auto'; choose a concrete language".into(),
        )),
        "en" | "eng" => Ok(Language::English),
        "fa" | "fas" => Ok(Language::Persian),
        _ => Ok(Language::Other(value.to_owned())),
    }
}

fn parse_ocr_languages(value: &str) -> Result<Vec<OcrLanguage>, CliError> {
    let mut languages = Vec::new();

    for part in value.split('+') {
        let language = match part.trim().to_ascii_lowercase().as_str() {
            "en" | "eng" => OcrLanguage::English,
            "fa" | "fas" => OcrLanguage::Persian,
            other => {
                return Err(CliError(format!(
                    "unsupported OCR language '{other}'; currently supported: eng, fas"
                )));
            }
        };

        if !languages.contains(&language) {
            languages.push(language);
        }
    }

    if languages.is_empty() {
        return Err(CliError("at least one OCR language is required".into()));
    }

    Ok(languages)
}

fn parse_dimension(value: &str, option: &str) -> Result<u32, CliError> {
    let dimension = value
        .parse::<u32>()
        .map_err(|_| CliError(format!("{option} must be a positive integer")))?;

    if dimension == 0 {
        return Err(CliError(format!("{option} must be greater than zero")));
    }

    Ok(dimension)
}

fn parse_ocr_mode(value: &str) -> Result<PageSegmentationMode, CliError> {
    match value {
        "auto" => Ok(PageSegmentationMode::Auto),
        "block" => Ok(PageSegmentationMode::SingleBlock),
        "line" => Ok(PageSegmentationMode::SingleLine),
        _ => Err(CliError(format!(
            "unsupported OCR mode '{value}'; expected auto, block, or line"
        ))),
    }
}

struct EmbeddedBridge(PathBuf);

impl Drop for EmbeddedBridge {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn resolve_argos_bridge(
    configured_path: Option<&Path>,
) -> Result<(PathBuf, Option<EmbeddedBridge>), Box<dyn Error>> {
    if let Some(path) = configured_path {
        return Ok((path.to_owned(), None));
    }

    let path = env::temp_dir().join(format!("raven-argos-bridge-{}.py", std::process::id()));
    std::fs::write(&path, ARGOS_BRIDGE_SCRIPT)?;
    Ok((path.clone(), Some(EmbeddedBridge(path))))
}

/// Fail before region capture when the configured interpreter cannot import Argos.
fn ensure_argos_available(python: &Path) -> Result<(), CliError> {
    let output = Command::new(python)
        .args(["-c", "import argostranslate.translate"])
        .output()
        .map_err(|error| {
            CliError(format!(
                "could not run the configured Python interpreter '{}': {error}",
                python.display()
            ))
        })?;

    if !output.status.success() {
        return Err(CliError(format!(
            "Argos is selected, but the configured Python interpreter '{}' cannot import              argostranslate. Open raven-config → Backend → Python interpreter and select              the interpreter from the virtual environment where argostranslate is installed.              You can verify it with: {} -c \"import argostranslate.translate\"",
            python.display(),
            python.display()
        )));
    }

    Ok(())
}

async fn run_with_engine<E: TranslationEngine>(
    engine: &E,
    options: &Options,
) -> Result<(), Box<dyn Error>> {
    let request = RegionTranslationRequest::new(
        options.ocr_languages.clone(),
        options.source_language.clone(),
        options.target_language.clone(),
    )
    .with_ocr_mode(options.ocr_mode);

    eprintln!("Select a screen region to translate...");

    let result = translate_region(engine, &request).await?;

    println!("Recognized text:\n{}\n", result.recognized_text);
    println!("Translated text:\n{}", result.translation.translated_text);

    if options.show_overlay {
        let overlay_config =
            OverlayConfig::default().with_size(options.overlay_width, options.overlay_height);
        show_overlay_with_config(
            &result.translation.translated_text,
            &result.region_geometry,
            &overlay_config,
        )?;
    }

    Ok(())
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = env::args().skip(1).collect::<Vec<_>>();

    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print!("{HELP}");
        return Ok(());
    }

    let settings_path = AppSettings::default_path()?;
    let environment = EnvironmentOverrides::from_process_env();
    let options = load_options_from_path(&args, settings_path, environment).map_err(|error| {
        CliError(format!(
            "{error}\n\nRun 'raven-translate --help' for usage."
        ))
    })?;

    if options.save_settings {
        options.to_app_settings().save_default()?;
        eprintln!("Saved settings to the default configuration file.");
    }

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    match options.engine {
        EngineChoice::Argos => {
            let argos_dir = options.argos_dir.as_deref().ok_or_else(|| {
                CliError(
                    "Argos data directory is required; use --argos-dir or RAVEN_ARGOS_DIR"
                        .to_owned(),
                )
            })?;
            ensure_argos_available(&options.argos_python)?;
            let (bridge, _bridge_guard) = resolve_argos_bridge(options.argos_bridge.as_deref())?;
            let engine = ArgosEngine::new(
                options.argos_python.clone(),
                bridge,
                argos_dir.to_path_buf(),
            );
            runtime.block_on(run_with_engine(&engine, &options))
        }
        EngineChoice::LibreTranslate => {
            let endpoint = options.libretranslate_url.as_ref().ok_or_else(|| {
                CliError(
                    "LibreTranslate URL is required; use --libretranslate-url or \
                     RAVEN_LIBRETRANSLATE_URL"
                        .to_owned(),
                )
            })?;
            if endpoint.trim().is_empty() {
                return Err(CliError("LibreTranslate URL cannot be empty".to_owned()).into());
            }
            let engine = LibreTranslateEngine::new(endpoint.trim().to_owned());
            if let Some(api_key) = options.libretranslate_api_key.as_ref() {
                let authenticated = engine.with_api_key(api_key.to_owned());
                runtime.block_on(run_with_engine(&authenticated, &options))
            } else {
                runtime.block_on(run_with_engine(&engine, &options))
            }
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("raven-translate: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn defaults_languages_from_app_settings() {
        let options = Options::parse(&[]).unwrap();

        assert_eq!(options.source_language, Language::English);
        assert_eq!(options.target_language, Language::Persian);
    }

    #[test]
    fn parses_basic_argos_configuration() {
        let options = Options::parse(&args(&[
            "--source-language",
            "en",
            "--target-language",
            "fa",
            "--argos-dir",
            "/tmp/argos",
            "--no-overlay",
        ]))
        .unwrap();

        assert_eq!(options.source_language, Language::English);
        assert_eq!(options.target_language, Language::Persian);
        assert_eq!(
            options.ocr_languages,
            vec![OcrLanguage::English, OcrLanguage::Persian]
        );
        assert_eq!(options.engine, EngineChoice::Argos);
        assert!(!options.show_overlay);
        assert_eq!(options.overlay_width, 480);
        assert_eq!(options.overlay_height, 160);
    }

    #[test]
    fn accepts_libretranslate_auto_source() {
        let options = Options::parse(&args(&[
            "--engine",
            "libretranslate",
            "--libretranslate-url",
            "https://translate.example",
            "--source-language",
            "auto",
            "--target-language",
            "fa",
        ]))
        .unwrap();

        assert_eq!(options.source_language, Language::Auto);
        assert_eq!(options.engine, EngineChoice::LibreTranslate);
    }

    #[test]
    fn rejects_automatic_target_language() {
        let error = Options::parse(&args(&[
            "--source-language",
            "en",
            "--target-language",
            "auto",
        ]))
        .unwrap_err();

        assert!(error.to_string().contains("target language cannot"));
    }

    #[test]
    fn rejects_argos_automatic_source_language() {
        let error = Options::parse(&args(&[
            "--source-language",
            "auto",
            "--target-language",
            "fa",
            "--argos-dir",
            "/tmp/argos",
        ]))
        .unwrap_err();

        assert!(error.to_string().contains("Argos requires"));
    }

    #[test]
    fn parses_custom_overlay_dimensions() {
        let options = Options::parse(&args(&[
            "--source-language",
            "en",
            "--target-language",
            "fa",
            "--overlay-width",
            "800",
            "--overlay-height",
            "600",
        ]))
        .unwrap();

        assert_eq!(options.overlay_width, 800);
        assert_eq!(options.overlay_height, 600);
    }

    #[test]
    fn rejects_zero_overlay_dimensions() {
        assert!(parse_dimension("0", "--overlay-width").is_err());
    }

    #[test]
    fn parses_and_deduplicates_ocr_languages() {
        assert_eq!(
            parse_ocr_languages("eng+fas+eng").unwrap(),
            vec![OcrLanguage::English, OcrLanguage::Persian]
        );
    }

    #[test]
    fn reads_saved_preferences_when_cli_options_are_omitted() {
        let settings = AppSettings {
            translation_engine: "libretranslate".to_owned(),
            source_language: "auto".to_owned(),
            target_language: "fa".to_owned(),
            libretranslate_url: Some("https://translate.example".to_owned()),
            overlay_width: 900,
            overlay_height: 500,
            show_overlay: false,
            ..AppSettings::default()
        };

        let options =
            Options::parse_with_settings(&[], settings, EnvironmentOverrides::default()).unwrap();

        assert_eq!(options.engine, EngineChoice::LibreTranslate);
        assert_eq!(options.source_language, Language::Auto);
        assert_eq!(options.target_language, Language::Persian);
        assert_eq!(options.overlay_width, 900);
        assert_eq!(options.overlay_height, 500);
        assert!(!options.show_overlay);
        assert_eq!(
            options.libretranslate_url.as_deref(),
            Some("https://translate.example")
        );
    }

    #[test]
    fn loads_gui_saved_preferences_from_the_shared_config_file() {
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
        let directory = env::temp_dir().join(format!(
            "raven-cli-settings-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let settings_path = directory.join("settings.json");

        let saved = AppSettings {
            translation_engine: "libretranslate".to_owned(),
            source_language: "auto".to_owned(),
            target_language: "fa".to_owned(),
            ocr_languages: vec!["fas".to_owned()],
            ocr_mode: "line".to_owned(),
            argos_dir: Some(PathBuf::from("/saved/argos")),
            argos_python: PathBuf::from("/saved/python"),
            argos_bridge: Some(PathBuf::from("/saved/bridge.py")),
            libretranslate_url: Some("https://translate.example".to_owned()),
            overlay_width: 920,
            overlay_height: 510,
            show_overlay: false,
        };
        saved.save_to(&settings_path).unwrap();

        let options =
            load_options_from_path(&[], &settings_path, EnvironmentOverrides::default()).unwrap();

        assert_eq!(options.engine, EngineChoice::LibreTranslate);
        assert_eq!(options.source_language, Language::Auto);
        assert_eq!(options.target_language, Language::Persian);
        assert_eq!(options.ocr_languages, vec![OcrLanguage::Persian]);
        assert_eq!(options.ocr_mode, PageSegmentationMode::SingleLine);
        assert_eq!(options.argos_dir, Some(PathBuf::from("/saved/argos")));
        assert_eq!(options.argos_python, PathBuf::from("/saved/python"));
        assert_eq!(
            options.argos_bridge,
            Some(PathBuf::from("/saved/bridge.py"))
        );
        assert_eq!(
            options.libretranslate_url.as_deref(),
            Some("https://translate.example")
        );
        assert_eq!(options.overlay_width, 920);
        assert_eq!(options.overlay_height, 510);
        assert!(!options.show_overlay);

        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn command_line_options_override_saved_preferences() {
        let settings = AppSettings {
            source_language: "fa".to_owned(),
            target_language: "en".to_owned(),
            overlay_width: 640,
            overlay_height: 480,
            show_overlay: false,
            ..AppSettings::default()
        };

        let options = Options::parse_with_settings(
            &args(&[
                "--source-language",
                "en",
                "--target-language",
                "fa",
                "--overlay",
                "--overlay-width",
                "900",
            ]),
            settings,
            EnvironmentOverrides::default(),
        )
        .unwrap();

        assert_eq!(options.source_language, Language::English);
        assert_eq!(options.target_language, Language::Persian);
        assert_eq!(options.overlay_width, 900);
        assert_eq!(options.overlay_height, 480);
        assert!(options.show_overlay);
    }

    #[test]
    fn environment_overrides_saved_backend_paths_but_cli_has_final_precedence() {
        let settings = AppSettings {
            argos_dir: Some(PathBuf::from("/saved/argos")),
            ..AppSettings::default()
        };
        let environment = EnvironmentOverrides {
            argos_dir: Some(PathBuf::from("/environment/argos")),
            ..EnvironmentOverrides::default()
        };

        let environment_options = Options::parse_with_settings(
            &[],
            settings.clone(),
            EnvironmentOverrides {
                argos_dir: Some(PathBuf::from("/environment/argos")),
                ..EnvironmentOverrides::default()
            },
        )
        .unwrap();

        assert_eq!(
            environment_options.argos_dir,
            Some(PathBuf::from("/environment/argos"))
        );

        let cli_options = Options::parse_with_settings(
            &args(&[
                "--source-language",
                "en",
                "--target-language",
                "fa",
                "--argos-dir",
                "/cli/argos",
            ]),
            settings,
            environment,
        )
        .unwrap();

        assert_eq!(cli_options.argos_dir, Some(PathBuf::from("/cli/argos")));
    }

    #[test]
    fn save_settings_flag_is_explicit_and_api_key_stays_runtime_only() {
        let options = Options::parse_with_settings(
            &args(&[
                "--source-language",
                "en",
                "--target-language",
                "fa",
                "--save-settings",
            ]),
            AppSettings::default(),
            EnvironmentOverrides {
                libretranslate_api_key: Some("secret".to_owned()),
                ..EnvironmentOverrides::default()
            },
        )
        .unwrap();

        assert!(options.save_settings);
        assert_eq!(options.libretranslate_api_key.as_deref(), Some("secret"));
        let settings = options.to_app_settings();
        assert_eq!(settings.source_language, "en");
        assert_eq!(settings.target_language, "fa");
        assert_eq!(settings.libretranslate_url, None);
    }

    #[cfg(unix)]
    fn fake_python_interpreter(contents: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);
        let path = env::temp_dir().join(format!(
            "raven-fake-python-{}-{}.sh",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, contents).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o700);
        std::fs::set_permissions(&path, permissions).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn argos_preflight_accepts_an_interpreter_with_the_package() {
        let interpreter = fake_python_interpreter("#!/bin/sh\nexit 0\n");

        ensure_argos_available(&interpreter).unwrap();

        std::fs::remove_file(interpreter).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn argos_preflight_explains_a_missing_python_package() {
        let interpreter = fake_python_interpreter(
            "#!/bin/sh\necho 'No module named argostranslate' >&2\nexit 1\n",
        );

        let error = ensure_argos_available(&interpreter).unwrap_err();

        assert!(error.to_string().contains("cannot import argostranslate"));
        assert!(error.to_string().contains("raven-config"));
        assert!(
            error
                .to_string()
                .contains(&interpreter.display().to_string())
        );

        std::fs::remove_file(interpreter).unwrap();
    }

    #[test]
    fn materializes_and_cleans_up_embedded_argos_bridge() {
        let (path, guard) = resolve_argos_bridge(None).unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), ARGOS_BRIDGE_SCRIPT);

        drop(guard);
        assert!(!path.exists());
    }
}
