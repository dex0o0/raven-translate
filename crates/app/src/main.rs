use std::{
    env,
    error::Error,
    fmt,
    path::{Path, PathBuf},
};

use raven_core::{
    ArgosEngine, Language, LibreTranslateEngine, OcrLanguage, PageSegmentationMode,
    RegionTranslationRequest, TranslationEngine, translate_region,
};
use raven_overlay::{OverlayConfig, show_overlay_with_config};

const ARGOS_BRIDGE_SCRIPT: &str = include_str!("../../translation/python/argos_bridge.py");

const HELP: &str = "\
Raven Translate

USAGE:
    raven --source-language <LANG> --target-language <LANG> [OPTIONS]

REQUIRED:
    --source-language <LANG>     Source language: en, fa, auto, or another backend code
    --target-language <LANG>    Target language: en, fa, or another backend code

OPTIONS:
    --engine <NAME>             Translation backend: argos (default) or libretranslate
    --ocr-languages <LIST>      Tesseract languages joined by '+': eng, fas (default: eng+fas)
    --ocr-mode <MODE>           OCR segmentation: auto (default), block, or line
    --argos-dir <PATH>          Argos data root; may also be set with RAVEN_ARGOS_DIR
    --argos-python <PATH>       Python interpreter (default: python3)
    --argos-bridge <PATH>       Use an external bridge script instead of the embedded script
    --libretranslate-url <URL>  LibreTranslate server base URL
    --overlay-width <PX>        Overlay width in pixels (default: 480)
    --overlay-height <PX>       Overlay height in pixels (default: 160)
    --no-overlay                Print the result without opening a YAD window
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
    fn parse(args: &[String]) -> Result<Self, CliError> {
        let mut source_language = None;
        let mut target_language = None;
        let mut ocr_languages = vec![OcrLanguage::English, OcrLanguage::Persian];
        let mut ocr_mode = PageSegmentationMode::Auto;
        let mut engine = EngineChoice::Argos;
        let mut argos_dir = env::var_os("RAVEN_ARGOS_DIR").map(PathBuf::from);
        let mut argos_python = env::var_os("RAVEN_ARGOS_PYTHON")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("python3"));
        let mut argos_bridge = env::var_os("RAVEN_ARGOS_BRIDGE").map(PathBuf::from);
        let mut libretranslate_url = env::var("RAVEN_LIBRETRANSLATE_URL").ok();
        let libretranslate_api_key = env::var("RAVEN_LIBRETRANSLATE_API_KEY").ok();
        let mut show_overlay = true;
        let mut overlay_width = 480;
        let mut overlay_height = 160;

        let mut index = 0;
        while index < args.len() {
            let flag = args[index].as_str();
            index += 1;

            match flag {
                "--source-language" => {
                    source_language =
                        Some(parse_language(take_value(args, &mut index, flag)?, true)?);
                }
                "--target-language" => {
                    target_language =
                        Some(parse_language(take_value(args, &mut index, flag)?, false)?);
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
                "--no-overlay" => show_overlay = false,
                "-h" | "--help" => {
                    return Err(CliError("help requested".to_owned()));
                }
                value => return Err(CliError(format!("unknown option '{value}'"))),
            }
        }

        let source_language = source_language
            .ok_or_else(|| CliError("missing required --source-language".to_owned()))?;
        let target_language = target_language
            .ok_or_else(|| CliError("missing required --target-language".to_owned()))?;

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
        })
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

    let options = Options::parse(&args)
        .map_err(|error| CliError(format!("{error}\n\nRun 'raven --help' for usage.")))?;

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
        eprintln!("raven: {error}");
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
    fn requires_source_and_target_languages() {
        let error = Options::parse(&[]).unwrap_err();
        assert!(error.to_string().contains("--source-language"));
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
    fn materializes_and_cleans_up_embedded_argos_bridge() {
        let (path, guard) = resolve_argos_bridge(None).unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), ARGOS_BRIDGE_SCRIPT);

        drop(guard);
        assert!(!path.exists());
    }
}
