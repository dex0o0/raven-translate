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
            width: 480,
            height: 160,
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
    let geometry = format!(
        "{}x{}{}{}",
        config.width,
        config.height,
        signed_offset(x),
        signed_offset(y)
    );
    let timeout = format!("--timeout={}", config.timeout_seconds);
    let window_geometry = format!("--geometry={geometry}");

    let mut child = Command::new(&config.yad_binary)
        .args([
            "--text-info",
            "--wrap",
            "--no-buttons",
            "--undecorated",
            "--on-top",
            "--skip-taskbar",
            &timeout,
            &window_geometry,
            "--title=Raven Translate",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(OverlayError::CommandStart)?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes()).map_err(|error| {
            OverlayError::CommandStart(io::Error::other(error))
        })?;
    }

    let output = child.wait_with_output().map_err(OverlayError::CommandStart)?;
    if !output.status.success() {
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

fn signed_offset(value: i32) -> String {
    if value >= 0 {
        format!("+{value}")
    } else {
        value.to_string()
    }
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

    #[test]
    fn formats_negative_window_offsets() {
        assert_eq!(signed_offset(-20), "-20");
        assert_eq!(signed_offset(20), "+20");
    }

    #[test]
    fn rejects_empty_overlay_text_before_spawning() {
        let error = show_overlay_with_config(
            "  ",
            "0,0 100x100",
            &OverlayConfig::new("missing-yad"),
        )
        .unwrap_err();

        assert!(matches!(error, OverlayError::EmptyText));
    }
}
