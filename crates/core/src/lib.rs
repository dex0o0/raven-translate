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
    /// Selected screen region in slurp format (x,y widthxheight).
    pub region_geometry: String,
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
    let image = capture_region_with_config(capture_config)?;
    let region_geometry = image.geometry().to_owned();
    let recognized_text = raven_ocr::extract_text_from_bytes_with_config(
        image.as_png_bytes(),
        &request.ocr_languages,
        request.ocr_mode,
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
        region_geometry,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        fs,
        future::Future,
        os::unix::fs::PermissionsExt,
        sync::atomic::{AtomicU64, Ordering},
        task::{Context, Poll, Waker},
    };

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct MockEngine;

    impl TranslationEngine for MockEngine {
        fn translate(
            &self,
            request: &TranslationRequest,
        ) -> impl Future<Output = Result<TranslationResponse, TranslationError>> + Send {
            let translated_text = format!(
                "{} translated to {}",
                request.text,
                request.target_language.code().unwrap()
            );

            async move {
                Ok(TranslationResponse {
                    translated_text,
                    detected_source_language: None,
                })
            }
        }

        fn name(&self) -> &'static str {
            "mock"
        }
    }

    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = Box::pin(future);
        let waker = Waker::noop();
        let mut context = Context::from_waker(waker);

        loop {
            if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return output;
            }
        }
    }

    fn make_executable(path: &std::path::Path, contents: &str) {
        fs::write(path, contents).unwrap();
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).unwrap();
    }

    #[test]
    fn captures_recognizes_and_translates_with_independent_language_settings() {
        let test_dir = std::env::temp_dir().join(format!(
            "raven-core-pipeline-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&test_dir).unwrap();

        let slurp = test_dir.join("slurp");
        let grim = test_dir.join("grim");
        let tesseract = test_dir.join("tesseract");

        make_executable(&slurp, "#!/bin/sh\nprintf '0,0 10x10\\n'\n");
        make_executable(&grim, "#!/bin/sh\nprintf '\\211PNG\\r\\n\\032\\n'\n");
        make_executable(
            &tesseract,
            "#!/bin/sh\ncat >/dev/null\nprintf 'recognized words\\n'\n",
        );

        let request = RegionTranslationRequest::new(
            vec![OcrLanguage::English, OcrLanguage::Persian],
            Language::English,
            Language::Persian,
        )
        .with_ocr_mode(PageSegmentationMode::SingleBlock);

        let result = block_on(translate_region_with_config(
            &MockEngine,
            &request,
            &CaptureConfig::new(slurp, grim),
            &OcrConfig::new(tesseract),
        ));

        let _ = fs::remove_dir_all(&test_dir);

        let result = result.expect("the complete pipeline should succeed");
        assert_eq!(result.recognized_text, "recognized words");
        assert_eq!(result.region_geometry, "0,0 10x10");
        assert_eq!(
            result.translation.translated_text,
            "recognized words translated to fa"
        );
    }
}
