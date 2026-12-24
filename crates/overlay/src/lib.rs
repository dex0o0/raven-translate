use std::{
    io::{self, Write},
    path::PathBuf,
    process::{Command, Stdio},
};

/// Configuration for the external YAD overlay window.
#[derive(Debug, Clone)]
pub struct OverlayConfig {
    yad_binary: PathBuf,
    timeout_seconds: u32,
    width: u32,
    height: u32,
    vertical_offset: i32,
}

impl OverlayConfig {
    /// Creates an overlay configuration using the given YAD executable.
    pub fn new(yad_binary: impl Into<PathBuf>) -> Self {
        Self {
            yad_binary: yad_binary.into(),
            timeout_seconds: 8,
            width: 960,
            height: 640,
            vertical_offset: 12,
        }
    }

    /// Sets how long the overlay remains visible.
    pub fn with_timeout_seconds(mut self, seconds: u32) -> Self {
        self.timeout_seconds = seconds;
        self
    }

    /// Sets the overlay window dimensions.
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width.max(1);
        self.height = height.max(1);
        self
    }

    /// Sets the gap between the selected region and the overlay.
    pub fn with_vertical_offset(mut self, offset: i32) -> Self {
        self.vertical_offset = offset;
        self
    }
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self::new("yad")
    }
}

/// Errors returned while displaying translated text.
#[derive(Debug)]
pub enum OverlayError {
    EmptyText,
    InvalidGeometry(String),
    CommandStart(io::Error),
    DisplayFailed {
        status: std::process::ExitStatus,
        stderr: String,
    },
}

impl std::fmt::Display for OverlayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyText => write!(f, "overlay text cannot be empty"),
            Self::InvalidGeometry(value) => {
                write!(f, "invalid slurp region geometry: {value}")
            }
            Self::CommandStart(error) => write!(f, "failed to start YAD: {error}"),
            Self::DisplayFailed { status, stderr } => {
                write!(f, "YAD overlay failed ({status}): {}", stderr.trim())
            }
        }
    }
}

impl std::error::Error for OverlayError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CommandStart(error) => Some(error),
            _ => None,
        }
    }
}

/// Displays translated text below the selected screen region using YAD.
///
/// YAD must be installed and available in PATH. The function waits until the
/// overlay is closed or its configured timeout expires.
pub fn show_overlay(text: &str, region_geometry: &str) -> Result<(), OverlayError> {
    show_overlay_with_config(text, region_geometry, &OverlayConfig::default())
}

/// Displays translated text with an explicit YAD configuration.
pub fn show_overlay_with_config(
    text: &str,
    region_geometry: &str,
    config: &OverlayConfig,
) -> Result<(), OverlayError> {
    if text.trim().is_empty() {
        return Err(OverlayError::EmptyText);
    }

    let (x, y, _, region_height) = parse_geometry(region_geometry)?;
    let y = y
        .saturating_add(region_height.min(i32::MAX as u32) as i32)
        .saturating_add(config.vertical_offset);
    let width = format!("--width={}", config.width);
    let height = format!("--height={}", config.height);
    let position_x = format!("--posx={x}");
    let position_y = format!("--posy={y}");
    let timeout = format!("--timeout={}", config.timeout_seconds);

    let mut child = Command::new(&config.yad_binary)
        .args([
            "--text-info",
            "--wrap",
            "--no-buttons",
            "--undecorated",
            "--on-top",
            "--skip-taskbar",
            &timeout,
            &width,
            &height,
            &position_x,
            &position_y,
            "--title=Raven Translate",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(OverlayError::CommandStart)?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|error| OverlayError::CommandStart(io::Error::other(error)))?;
    }

    let output = child
        .wait_with_output()
        .map_err(OverlayError::CommandStart)?;
    // YAD returns 70 when the timeout expires and 252 when the user closes
    // the dialog with Escape or the window controls. Both are normal exits.
    if !output.status.success() && !matches!(output.status.code(), Some(70 | 252)) {
        return Err(OverlayError::DisplayFailed {
            status: output.status,
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }

    Ok(())
}

fn parse_geometry(value: &str) -> Result<(i32, i32, u32, u32), OverlayError> {
    let invalid = || OverlayError::InvalidGeometry(value.to_owned());
    let mut parts = value.split_whitespace();
    let position = parts.next().ok_or_else(invalid)?;
    let dimensions = parts.next().ok_or_else(invalid)?;
    if parts.next().is_some() {
        return Err(invalid());
    }

    let (x, y) = position.split_once(',').ok_or_else(invalid)?;
    let (width, height) = dimensions.split_once('x').ok_or_else(invalid)?;

    Ok((
        x.parse().map_err(|_| invalid())?,
        y.parse().map_err(|_| invalid())?,
        width.parse().map_err(|_| invalid())?,
        height.parse().map_err(|_| invalid())?,
    ))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_slurp_geometry() {
        assert_eq!(parse_geometry("12,34 560x240").unwrap(), (12, 34, 560, 240));
    }

    #[test]
    fn rejects_malformed_geometry() {
        assert!(matches!(
            parse_geometry("not geometry"),
            Err(OverlayError::InvalidGeometry(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn passes_explicit_window_size_and_accepts_normal_yad_close_codes() {
        use std::{
            fs,
            os::unix::fs::PermissionsExt,
            sync::atomic::{AtomicU64, Ordering},
        };

        static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

        let directory = std::env::temp_dir().join(format!(
            "raven-overlay-test-{}-{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();

        let yad = directory.join("yad");
        let arguments_path = directory.join("arguments");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\ncat >/dev/null\nexit 252\n",
            arguments_path.display()
        );
        fs::write(&yad, script).unwrap();

        let mut permissions = fs::metadata(&yad).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&yad, permissions).unwrap();

        let config = OverlayConfig::new(&yad)
            .with_size(960, 640)
            .with_vertical_offset(10);

        show_overlay_with_config("translated text", "100,200 300x400", &config).unwrap();

        let arguments = fs::read_to_string(&arguments_path).unwrap();
        for expected in ["--width=960", "--height=640", "--posx=100", "--posy=610"] {
            assert!(
                arguments.lines().any(|argument| argument == expected),
                "missing YAD argument: {expected}"
            );
        }
        assert!(!arguments.contains("--geometry="));

        let timeout_script = script.replace("exit 252", "exit 70");
        fs::write(&yad, timeout_script).unwrap();
        show_overlay_with_config("translated text", "100,200 300x400", &config).unwrap();

        assert_eq!(OverlayConfig::default().width, 960);
        assert_eq!(OverlayConfig::default().height, 640);

        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn rejects_empty_overlay_text_before_spawning() {
        let error =
            show_overlay_with_config("  ", "0,0 100x100", &OverlayConfig::new("missing-yad"))
                .unwrap_err();

        assert!(matches!(error, OverlayError::EmptyText));
    }
}
