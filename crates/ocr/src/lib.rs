use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    string::FromUtf8Error,
    sync::atomic::{AtomicU64, Ordering},
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrLanguage {
    English,
    Persian,
}

impl OcrLanguage {
    fn code(self) -> &'static str {
        match self {
            Self::English => "eng",
            Self::Persian => "fas",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSegmentationMode {
    Auto,
    SingleBlock,
    SingleLine,
}

impl PageSegmentationMode {
    fn code(self) -> &'static str {
        match self {
            Self::Auto => "3",
            Self::SingleBlock => "6",
            Self::SingleLine => "7",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OcrOptions {
    pub mode: PageSegmentationMode,
    pub preprocess: bool,
}

impl Default for OcrOptions {
    fn default() -> Self {
        Self {
            mode: PageSegmentationMode::Auto,
            preprocess: false,
        }
    }
}

/// Configuration for the external Tesseract executable.
#[derive(Debug, Clone)]
pub struct OcrConfig {
    tesseract_binary: PathBuf,
}

impl OcrConfig {
    /// Creates an OCR configuration with an explicit Tesseract executable path.
    ///
    /// This also allows tests to supply a small substitute executable.
    pub fn new(tesseract_binary: impl Into<PathBuf>) -> Self {
        Self {
            tesseract_binary: tesseract_binary.into(),
        }
    }
}

impl Default for OcrConfig {
    fn default() -> Self {
        Self::new("tesseract")
    }
}

#[derive(Debug)]
pub enum OcrError {
    NoLanguagesSelected,
    ExecutionFailed(io::Error),
    InputWriteFailed(io::Error),
    OutputReadFailed(io::Error),
    ProcessFailed(String),
    InvalidUtf8(FromUtf8Error),
    PreprocessExecutionFailed(io::Error),
    PreprocessProcessFailed(String),
}

impl std::fmt::Display for OcrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoLanguagesSelected => {
                write!(f, "At least one OCR language must be selected")
            }
            Self::ExecutionFailed(error) => {
                write!(f, "Failed to execute Tesseract: {error}")
            }
            Self::InputWriteFailed(error) => {
                write!(f, "Failed to send image data to Tesseract: {error}")
            }
            Self::OutputReadFailed(error) => {
                write!(f, "Failed to read Tesseract output: {error}")
            }
            Self::ProcessFailed(error) => {
                write!(f, "Tesseract failed: {error}")
            }
            Self::InvalidUtf8(error) => {
                write!(f, "Tesseract returned invalid UTF-8: {error}")
            }
            Self::PreprocessExecutionFailed(error) => {
                write!(f, "Failed to execute ImageMagick: {error}")
            }
            Self::PreprocessProcessFailed(error) => {
                write!(f, "Image preprocessing failed: {error}")
            }
        }
    }
}

impl std::error::Error for OcrError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ExecutionFailed(error)
            | Self::InputWriteFailed(error)
            | Self::OutputReadFailed(error)
            | Self::PreprocessExecutionFailed(error) => Some(error),
            Self::InvalidUtf8(error) => Some(error),
            _ => None,
        }
    }
}

struct TempImage(PathBuf);

impl Drop for TempImage {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn preprocess_image(image_path: &Path) -> Result<TempImage, OcrError> {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);

    let output_path =
        std::env::temp_dir().join(format!("raven-ocr-{}-{counter}.png", std::process::id()));

    let output = Command::new("magick")
        .arg(image_path)
        .arg("-colorspace")
        .arg("Gray")
        .arg("-contrast-stretch")
        .arg("1%x1%")
        .arg("-resize")
        .arg("200%")
        .arg(&output_path)
        .output()
        .map_err(OcrError::PreprocessExecutionFailed)?;

    if !output.status.success() {
        return Err(OcrError::PreprocessProcessFailed(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }

    Ok(TempImage(output_path))
}

fn language_argument(languages: &[OcrLanguage]) -> String {
    languages
        .iter()
        .map(|language| language.code())
        .collect::<Vec<_>>()
        .join("+")
}

fn decode_tesseract_output(output: std::process::Output) -> Result<String, OcrError> {
    if !output.status.success() {
        return Err(OcrError::ProcessFailed(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }

    let text = String::from_utf8(output.stdout).map_err(OcrError::InvalidUtf8)?;

    Ok(text.trim().to_owned())
}

pub fn extract_text(image_path: &Path, languages: &[OcrLanguage]) -> Result<String, OcrError> {
    extract_text_with_options(image_path, languages, OcrOptions::default())
}

pub fn extract_text_with_mode(
    image_path: &Path,
    languages: &[OcrLanguage],
    mode: PageSegmentationMode,
) -> Result<String, OcrError> {
    extract_text_with_options(
        image_path,
        languages,
        OcrOptions {
            mode,
            ..OcrOptions::default()
        },
    )
}

pub fn extract_text_with_options(
    image_path: &Path,
    languages: &[OcrLanguage],
    options: OcrOptions,
) -> Result<String, OcrError> {
    if languages.is_empty() {
        return Err(OcrError::NoLanguagesSelected);
    }

    let processed_image = if options.preprocess {
        Some(preprocess_image(image_path)?)
    } else {
        None
    };

    let input_path = processed_image
        .as_ref()
        .map_or(image_path, |image| image.0.as_path());

    let output = Command::new("tesseract")
        .arg(input_path)
        .arg("stdout")
        .arg("-l")
        .arg(language_argument(languages))
        .arg("--psm")
        .arg(options.mode.code())
        .output()
        .map_err(OcrError::ExecutionFailed)?;

    decode_tesseract_output(output)
}

/// Extracts text from encoded image bytes without creating a temporary image file.
///
/// The image bytes are sent to Tesseract through standard input. Tesseract's
/// `stdin` input mode supports the same image formats as its file input mode.
pub fn extract_text_from_bytes(
    image_bytes: &[u8],
    languages: &[OcrLanguage],
) -> Result<String, OcrError> {
    extract_text_from_bytes_with_mode(image_bytes, languages, PageSegmentationMode::Auto)
}

/// Extracts text from encoded image bytes using the requested page segmentation mode.
pub fn extract_text_from_bytes_with_mode(
    image_bytes: &[u8],
    languages: &[OcrLanguage],
    mode: PageSegmentationMode,
) -> Result<String, OcrError> {
    extract_text_from_bytes_with_config(image_bytes, languages, mode, &OcrConfig::default())
}

/// Extracts text from encoded image bytes using an explicit Tesseract executable.
///
/// This is useful for custom installations and for tests that provide a
/// substitute executable.
pub fn extract_text_from_bytes_with_config(
    image_bytes: &[u8],
    languages: &[OcrLanguage],
    mode: PageSegmentationMode,
    config: &OcrConfig,
) -> Result<String, OcrError> {
    if languages.is_empty() {
        return Err(OcrError::NoLanguagesSelected);
    }

    let mut child = Command::new(&config.tesseract_binary)
        .arg("stdin")
        .arg("stdout")
        .arg("-l")
        .arg(language_argument(languages))
        .arg("--psm")
        .arg(mode.code())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(OcrError::ExecutionFailed)?;

    let write_result = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(image_bytes),
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(OcrError::InputWriteFailed(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "Tesseract stdin pipe was not available",
            )));
        }
    };

    if let Err(error) = write_result {
        let _ = child.kill();
        let _ = child.wait();
        return Err(OcrError::InputWriteFailed(error));
    }

    let output = child
        .wait_with_output()
        .map_err(OcrError::OutputReadFailed)?;

    decode_tesseract_output(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_language_list_without_running_external_tools() {
        let result = extract_text(Path::new("missing-image.png"), &[]);

        assert!(matches!(result, Err(OcrError::NoLanguagesSelected)));
    }

    #[test]
    fn rejects_empty_language_list_for_in_memory_images() {
        let result = extract_text_from_bytes(b"image-data", &[]);

        assert!(matches!(result, Err(OcrError::NoLanguagesSelected)));
    }

    #[test]
    fn default_options_disable_preprocessing() {
        assert_eq!(
            OcrOptions::default(),
            OcrOptions {
                mode: PageSegmentationMode::Auto,
                preprocess: false,
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn sends_image_bytes_to_tesseract_stdin() {
        use std::{
            fs,
            os::unix::fs::PermissionsExt,
            sync::atomic::{AtomicU64, Ordering},
        };

        static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

        let test_dir = std::env::temp_dir().join(format!(
            "raven-ocr-stdin-test-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&test_dir).unwrap();

        let script = test_dir.join("tesseract.tmp");
        let tesseract = test_dir.join("tesseract");
        fs::write(
            &script,
            r#"#!/bin/sh
[ "$#" -eq 6 ] || exit 41
[ "$1" = "stdin" ] || exit 42
[ "$2" = "stdout" ] || exit 43
[ "$3" = "-l" ] || exit 44
[ "$4" = "eng+fas" ] || exit 45
[ "$5" = "--psm" ] || exit 46
[ "$6" = "6" ] || exit 47
payload="$(cat)"
[ "$payload" = "test-image-payload" ] || exit 48
printf 'recognized text\n'
"#,
        )
        .unwrap();

        let mut permissions = fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
        fs::rename(&script, &tesseract).unwrap();

        let config = OcrConfig::new(&tesseract);
        let result = extract_text_from_bytes_with_config(
            b"test-image-payload",
            &[OcrLanguage::English, OcrLanguage::Persian],
            PageSegmentationMode::SingleBlock,
            &config,
        );

        let _ = fs::remove_dir_all(&test_dir);

        assert_eq!(result.unwrap(), "recognized text");
    }

    #[cfg(unix)]
    #[test]
    fn reports_tesseract_stderr_when_process_fails() {
        use std::{
            fs,
            os::unix::fs::PermissionsExt,
            sync::atomic::{AtomicU64, Ordering},
        };

        static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

        let test_dir = std::env::temp_dir().join(format!(
            "raven-ocr-failure-test-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&test_dir).unwrap();

        let tesseract = test_dir.join("tesseract");
        fs::write(
            &tesseract,
            "#!/bin/sh\ncat >/dev/null\necho 'mock OCR failure' >&2\nexit 2\n",
        )
        .unwrap();

        let mut permissions = fs::metadata(&tesseract).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&tesseract, permissions).unwrap();

        let config = OcrConfig::new(&tesseract);
        let result = extract_text_from_bytes_with_config(
            b"test-image-payload",
            &[OcrLanguage::English],
            PageSegmentationMode::Auto,
            &config,
        );

        let _ = fs::remove_dir_all(&test_dir);

        assert!(matches!(
            result,
            Err(OcrError::ProcessFailed(message)) if message == "mock OCR failure"
        ));
    }
}
