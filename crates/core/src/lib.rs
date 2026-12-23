use std::path::Path;

pub use raven_capture::{
    CaptureConfig, CaptureError, CapturedImage, capture_region, capture_region_with_config,
};
pub use raven_ocr::{OcrLanguage, OcrOptions, PageSegmentationMode};

#[derive(Debug)]
pub enum CoreError {
    Ocr(raven_ocr::OcrError),
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ocr(error) => write!(f, "OCR error: {error}"),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<raven_ocr::OcrError> for CoreError {
    fn from(error: raven_ocr::OcrError) -> Self {
        Self::Ocr(error)
    }
}

pub fn recognize_image(image_path: &Path, languages: &[OcrLanguage]) -> Result<String, CoreError> {
    recognize_image_with_options(image_path, languages, OcrOptions::default())
}

pub fn recognize_image_with_options(
    image_path: &Path,
    languages: &[OcrLanguage],
    options: OcrOptions,
) -> Result<String, CoreError> {
    let text = raven_ocr::extract_text_with_options(image_path, languages, options)?;

    Ok(text)
}
