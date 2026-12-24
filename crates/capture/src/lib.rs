use std::{
    io,
    path::PathBuf,
    process::{Command, ExitStatus},
};

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Paths to the external Wayland screenshot utilities.
///
/// The defaults expect `slurp` and `grim` to be available in `PATH`.
#[derive(Debug, Clone)]
pub struct CaptureConfig {
    slurp_binary: PathBuf,
    grim_binary: PathBuf,
}

impl CaptureConfig {
    /// Creates a capture configuration with explicit executable paths.
    ///
    /// This is useful for custom installations and for tests that provide
    /// substitute executables.
    pub fn new(slurp_binary: impl Into<PathBuf>, grim_binary: impl Into<PathBuf>) -> Self {
        Self {
            slurp_binary: slurp_binary.into(),
            grim_binary: grim_binary.into(),
        }
    }
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self::new("slurp", "grim")
    }
}

/// A captured PNG image kept in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedImage {
    png_bytes: Vec<u8>,
    geometry: String,
}

impl CapturedImage {
    /// Returns the captured PNG bytes.
    pub fn as_png_bytes(&self) -> &[u8] {
        &self.png_bytes
    }

    /// Returns the selected region geometry in slurp format (x,y widthxheight).
    pub fn geometry(&self) -> &str {
        &self.geometry
    }

    /// Consumes the image and returns its PNG bytes.
    pub fn into_png_bytes(self) -> Vec<u8> {
        self.png_bytes
    }
}

/// Errors returned while selecting or capturing a screen region.
#[derive(Debug)]
pub enum CaptureError {
    CommandStart { command: PathBuf, source: io::Error },
    SelectionFailed { status: ExitStatus, stderr: String },
    InvalidSelectionOutput(std::str::Utf8Error),
    EmptySelection,
    CaptureFailed { status: ExitStatus, stderr: String },
    InvalidPng,
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CommandStart { command, source } => {
                write!(f, "failed to start {}: {source}", command.display())
            }
            Self::SelectionFailed { status, stderr } => {
                write!(f, "slurp failed ({status}): {}", stderr.trim())
            }
            Self::InvalidSelectionOutput(error) => {
                write!(f, "slurp returned invalid UTF-8: {error}")
            }
            Self::EmptySelection => write!(f, "slurp returned an empty selection"),
            Self::CaptureFailed { status, stderr } => {
                write!(f, "grim failed ({status}): {}", stderr.trim())
            }
            Self::InvalidPng => write!(f, "grim did not return a valid PNG image"),
        }
    }
}

impl std::error::Error for CaptureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CommandStart { source, .. } => Some(source),
            Self::InvalidSelectionOutput(error) => Some(error),
            _ => None,
        }
    }
}

/// Opens an interactive region selector and captures the selected area.
///
/// The function invokes `slurp` to obtain the region geometry and then
/// invokes `grim` to write a PNG image to standard output. It does not use
/// a shell and does not create a temporary screenshot file.
///
/// Both executables must be available in `PATH`. The compositor must
/// support the Wayland screencopy protocol and the layer-shell protocol.
pub fn capture_region() -> Result<CapturedImage, CaptureError> {
    capture_region_with_config(&CaptureConfig::default())
}

/// Captures a selected region using the supplied executable paths.
pub fn capture_region_with_config(config: &CaptureConfig) -> Result<CapturedImage, CaptureError> {
    let selection = Command::new(&config.slurp_binary)
        .output()
        .map_err(|source| CaptureError::CommandStart {
            command: config.slurp_binary.clone(),
            source,
        })?;

    if !selection.status.success() {
        return Err(CaptureError::SelectionFailed {
            status: selection.status,
            stderr: String::from_utf8_lossy(&selection.stderr).into_owned(),
        });
    }

    let geometry = selection_geometry(&selection.stdout)?;

    let capture = Command::new(&config.grim_binary)
        .arg("-g")
        .arg(&geometry)
        .arg("-t")
        .arg("png")
        .arg("-")
        .output()
        .map_err(|source| CaptureError::CommandStart {
            command: config.grim_binary.clone(),
            source,
        })?;

    if !capture.status.success() {
        return Err(CaptureError::CaptureFailed {
            status: capture.status,
            stderr: String::from_utf8_lossy(&capture.stderr).into_owned(),
        });
    }

    CapturedImage::from_png(capture.stdout, geometry)
}

fn selection_geometry(stdout: &[u8]) -> Result<String, CaptureError> {
    let geometry = std::str::from_utf8(stdout)
        .map_err(CaptureError::InvalidSelectionOutput)?
        .trim();

    if geometry.is_empty() {
        return Err(CaptureError::EmptySelection);
    }

    Ok(geometry.to_owned())
}

impl CapturedImage {
    fn from_png(png_bytes: Vec<u8>, geometry: String) -> Result<Self, CaptureError> {
        if !png_bytes.starts_with(PNG_SIGNATURE) {
            return Err(CaptureError::InvalidPng);
        }

        Ok(Self {
            png_bytes,
            geometry,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_selection() {
        assert!(matches!(
            selection_geometry(b" \n\t"),
            Err(CaptureError::EmptySelection)
        ));
    }

    #[test]
    fn trims_selection_geometry() {
        assert_eq!(
            selection_geometry(b"  10,20 300x400\n").unwrap(),
            "10,20 300x400"
        );
    }

    #[test]
    fn rejects_invalid_png_output() {
        assert!(matches!(
            CapturedImage::from_png(b"not a png".to_vec(), "0,0 1x1".to_owned()),
            Err(CaptureError::InvalidPng)
        ));
    }

    #[test]
    fn accepts_png_output() {
        let png = b"\x89PNG\r\n\x1a\nexample".to_vec();
        let image = CapturedImage::from_png(png.clone(), "12,34 56x78".to_owned()).unwrap();

        assert_eq!(image.as_png_bytes(), png);
        assert_eq!(image.geometry(), "12,34 56x78");
        assert_eq!(image.clone().into_png_bytes(), png);
    }

    #[cfg(unix)]
    #[test]
    fn runs_slurp_then_grim_without_a_shell() {
        use std::{
            fs,
            os::unix::fs::PermissionsExt,
            sync::atomic::{AtomicU64, Ordering},
        };

        static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

        let test_dir = std::env::temp_dir().join(format!(
            "raven-capture-test-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&test_dir).unwrap();

        let slurp = test_dir.join("slurp");
        let grim = test_dir.join("grim");

        fs::write(&slurp, "#!/bin/sh\nprintf '%s\\n' '12,34 56x78'\n").unwrap();

        fs::write(
            &grim,
            "#!/bin/sh\nif [ \"$#\" -ne 5 ] || [ \"$1\" != \"-g\" ] || [ \"$2\" != \"12,34 56x78\" ] || [ \"$3\" != \"-t\" ] || [ \"$4\" != \"png\" ] || [ \"$5\" != \"-\" ]; then exit 42; fi\nprintf '\\211PNG\\r\\n\\032\\n'\n",
        )
        .unwrap();

        for executable in [&slurp, &grim] {
            let mut permissions = fs::metadata(executable).unwrap().permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(executable, permissions).unwrap();
        }

        let config = CaptureConfig::new(slurp.clone(), grim.clone());
        let result = capture_region_with_config(&config);

        let _ = fs::remove_dir_all(&test_dir);

        let image = result.expect("capture pipeline should return the PNG written by grim");
        assert_eq!(image.as_png_bytes(), &PNG_SIGNATURE[..]);
        assert_eq!(image.geometry(), "12,34 56x78");
    }
}
