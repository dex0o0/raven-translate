use std::path::Path;

pub use raven_capture::{
    CaptureConfig, CaptureError, CapturedImage, capture_region, capture_region_with_config,
};
pub use raven_ocr::{OcrConfig, OcrLanguage, OcrOptions, PageSegmentationMode};
pub use raven_translation::{
    ArgosEngine, Language, LibreTranslateEngine, TranslationEngine, TranslationError,
    TranslationRequest, TranslationResponse,
};

/// Translate text through any configured translation backend.
pub async fn translate_text<E: TranslationEngine>(
    engine: &E,
    request: &TranslationRequest,
) -> Result<TranslationResponse, TranslationError> {
    engine.translate(request).await
}

#[derive(Debug)]
pub enum CoreError {
    Capture(CaptureError),
    Ocr(raven_ocr::OcrError),
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Capture(error) => write!(f, "Screen capture error: {error}"),
            Self::Ocr(error) => write!(f, "OCR error: {error}"),
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Capture(error) => Some(error),
            Self::Ocr(error) => Some(error),
        }
    }
}

impl From<CaptureError> for CoreError {
    fn from(error: CaptureError) -> Self {
        Self::Capture(error)
    }
}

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

/// Capture a Wayland region and recognize its text using Tesseract.
pub fn recognize_region(languages: &[OcrLanguage]) -> Result<String, CoreError> {
    recognize_region_with_mode(languages, PageSegmentationMode::Auto)
}

pub fn recognize_region_with_mode(
    languages: &[OcrLanguage],
    mode: PageSegmentationMode,
) -> Result<String, CoreError> {
    recognize_region_with_config(
        languages,
        mode,
        &CaptureConfig::default(),
        &OcrConfig::default(),
    )
}

pub fn recognize_region_with_config(
    languages: &[OcrLanguage],
    mode: PageSegmentationMode,
    capture_config: &CaptureConfig,
    ocr_config: &OcrConfig,
) -> Result<String, CoreError> {
    let image = capture_region_with_config(capture_config)?;
    let text = raven_ocr::extract_text_from_bytes_with_config(
        image.as_png_bytes(),
        languages,
        mode,
        ocr_config,
    )?;
    Ok(text)
}
