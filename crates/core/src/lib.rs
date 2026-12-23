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

/// Settings for a complete region-capture, OCR, and translation operation.
///
/// OCR languages describe which scripts Tesseract should recognize. They are
/// independent from the source and target languages used by the translation
/// engine.
#[derive(Debug, Clone)]
pub struct RegionTranslationRequest {
    pub ocr_languages: Vec<OcrLanguage>,
    pub ocr_mode: PageSegmentationMode,
    pub source_language: Language,
    pub target_language: Language,
}

impl RegionTranslationRequest {
    pub fn new(
        ocr_languages: impl Into<Vec<OcrLanguage>>,
        source_language: Language,
        target_language: Language,
    ) -> Self {
        Self {
            ocr_languages: ocr_languages.into(),
            ocr_mode: PageSegmentationMode::Auto,
            source_language,
            target_language,
        }
    }

    pub fn with_ocr_mode(mut self, mode: PageSegmentationMode) -> Self {
        self.ocr_mode = mode;
        self
    }
}

/// The OCR output and its corresponding translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionTranslationResult {
    pub recognized_text: String,
    pub translation: TranslationResponse,
}

#[derive(Debug)]
pub enum CoreError {
    Capture(CaptureError),
    Ocr(raven_ocr::OcrError),
    Translation(TranslationError),
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Capture(error) => write!(f, "Screen capture error: {error}"),
            Self::Ocr(error) => write!(f, "OCR error: {error}"),
            Self::Translation(error) => write!(f, "Translation error: {error}"),
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Capture(error) => Some(error),
            Self::Ocr(error) => Some(error),
            Self::Translation(error) => Some(error),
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

impl From<TranslationError> for CoreError {
    fn from(error: TranslationError) -> Self {
        Self::Translation(error)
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

/// Capture a Wayland region, recognize its text, and translate the result.
///
/// The OCR language list and translation source language are deliberately
/// separate settings. Both translation languages are supplied by the caller;
/// the selected engine determines whether a source language of `Auto` is
/// supported.
pub async fn translate_region<E: TranslationEngine>(
    engine: &E,
    request: &RegionTranslationRequest,
) -> Result<RegionTranslationResult, CoreError> {
    translate_region_with_config(
        engine,
        request,
        &CaptureConfig::default(),
        &OcrConfig::default(),
    )
    .await
}

/// Configurable variant of [`translate_region`] for custom executables and tests.
pub async fn translate_region_with_config<E: TranslationEngine>(
    engine: &E,
    request: &RegionTranslationRequest,
    capture_config: &CaptureConfig,
    ocr_config: &OcrConfig,
) -> Result<RegionTranslationResult, CoreError> {
    let recognized_text = recognize_region_with_config(
        &request.ocr_languages,
        request.ocr_mode,
        capture_config,
        ocr_config,
    )?;

    let translation_request = TranslationRequest::new(
        recognized_text.clone(),
        request.source_language.clone(),
        request.target_language.clone(),
    );
    let translation = translate_text(engine, &translation_request).await?;

    Ok(RegionTranslationResult {
        recognized_text,
        translation,
    })
}
