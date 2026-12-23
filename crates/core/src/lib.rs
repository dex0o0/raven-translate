use std::path::Path;

pub use raven_capture::{
    CaptureConfig, CaptureError, CapturedImage, capture_region, capture_region_with_config,
};
pub use raven_ocr::{OcrConfig, OcrLanguage, OcrOptions, PageSegmentationMode};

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

/// Captures a Wayland screen region and recognizes its text using Tesseract.
///
/// The screenshot is passed to OCR in memory; no temporary image file is created.
pub fn recognize_region(languages: &[OcrLanguage]) -> Result<String, CoreError> {
    recognize_region_with_mode(languages, PageSegmentationMode::Auto)
}

/// Captures a Wayland screen region and recognizes its text using the requested
/// Tesseract page segmentation mode.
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

/// Captures a Wayland screen region and recognizes its text with explicit
/// executable configurations. This is useful for custom installations and tests.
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        sync::atomic::{AtomicU64, Ordering},
    };

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn write_executable(path: &Path, script: &str) {
        fs::write(path, script).unwrap();

        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).unwrap();
    }

    #[test]
    fn recognizes_a_selected_region_without_a_real_wayland_session() {
        let test_dir = std::env::temp_dir().join(format!(
            "raven-core-region-test-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&test_dir).unwrap();

        let slurp = test_dir.join("slurp");
        let grim = test_dir.join("grim");
        let tesseract = test_dir.join("tesseract");

        write_executable(&slurp, "#!/bin/sh\nprintf '%s\\n' '12,34 56x78'\n");
        write_executable(
            &grim,
            r#"#!/bin/sh
[ "$#" -eq 5 ] || exit 51
[ "$1" = "-g" ] || exit 52
[ "$2" = "12,34 56x78" ] || exit 53
[ "$3" = "-t" ] || exit 54
[ "$4" = "png" ] || exit 55
[ "$5" = "-" ] || exit 56
printf '\211PNG\r\n\032\nmock-image-data'
"#,
        );
        write_executable(
            &tesseract,
            r#"#!/bin/sh
[ "$#" -eq 6 ] || exit 61
[ "$1" = "stdin" ] || exit 62
[ "$2" = "stdout" ] || exit 63
[ "$3" = "-l" ] || exit 64
[ "$4" = "eng+fas" ] || exit 65
[ "$5" = "--psm" ] || exit 66
[ "$6" = "3" ] || exit 67
cat >/dev/null
printf 'recognized region text\n'
"#,
        );

        let capture_config = CaptureConfig::new(slurp.clone(), grim.clone());
        let ocr_config = OcrConfig::new(tesseract.clone());

        let result = recognize_region_with_config(
            &[OcrLanguage::English, OcrLanguage::Persian],
            PageSegmentationMode::Auto,
            &capture_config,
            &ocr_config,
        );

        let _ = fs::remove_dir_all(&test_dir);

        assert_eq!(result.unwrap(), "recognized region text");
    }

    #[test]
    fn reports_capture_errors_separately_from_ocr_errors() {
        let test_dir = std::env::temp_dir().join(format!(
            "raven-core-capture-error-test-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&test_dir).unwrap();

        let slurp = test_dir.join("slurp");
        let grim = test_dir.join("grim");
        let tesseract = test_dir.join("tesseract");

        write_executable(
            &slurp,
            "#!/bin/sh\necho 'selection cancelled' >&2\nexit 1\n",
        );
        write_executable(&grim, "#!/bin/sh\nexit 0\n");
        write_executable(&tesseract, "#!/bin/sh\nexit 0\n");

        let capture_config = CaptureConfig::new(slurp.clone(), grim.clone());
        let ocr_config = OcrConfig::new(tesseract.clone());

        let result = recognize_region_with_config(
            &[OcrLanguage::English],
            PageSegmentationMode::Auto,
            &capture_config,
            &ocr_config,
        );

        let _ = fs::remove_dir_all(&test_dir);

        assert!(matches!(result, Err(CoreError::Capture(_))));
    }
}
