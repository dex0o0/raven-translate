use std::{
    path::{Path, PathBuf},
    process::Command,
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

#[derive(Debug)]
pub enum OcrError {
    NoLanguagesSelected,
    ExecutionFailed(std::io::Error),
    ProcessFailed(String),
    InvalidUtf8(FromUtf8Error),
    PreprocessExecutionFailed(std::io::Error),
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

impl std::error::Error for OcrError {}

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

    let language_argument = languages
        .iter()
        .map(|language| language.code())
        .collect::<Vec<_>>()
        .join("+");

    let output = Command::new("tesseract")
        .arg(input_path)
        .arg("stdout")
        .arg("-l")
        .arg(language_argument)
        .arg("--psm")
        .arg(options.mode.code())
        .output()
        .map_err(OcrError::ExecutionFailed)?;

    if !output.status.success() {
        return Err(OcrError::ProcessFailed(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }

    let text = String::from_utf8(output.stdout).map_err(OcrError::InvalidUtf8)?;

    Ok(text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognize_screen_text() {
        let languages = [OcrLanguage::English, OcrLanguage::Persian];

        let normal = extract_text(Path::new("/tmp/raven-compare.png"), &languages);

        let processed = extract_text_with_options(
            Path::new("/tmp/raven-compare.png"),
            &languages,
            OcrOptions {
                mode: PageSegmentationMode::SingleBlock,
                preprocess: true,
            },
        );

        println!("--- Normal OCR ---\n{}", normal.unwrap());
        println!("--- Processed OCR ---\n{}", processed.unwrap());
    }
}
