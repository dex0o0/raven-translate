use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Persistent application preferences.
///
/// API keys are intentionally excluded. Keep secrets in environment variables
/// or a dedicated secret store instead of the general application config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Translation backend identifier (for example, argos or libretranslate).
    pub translation_engine: String,
    /// Translation source language code.
    pub source_language: String,
    /// Translation target language code.
    pub target_language: String,
    /// Tesseract language codes.
    pub ocr_languages: Vec<String>,
    /// OCR page segmentation mode (for example, auto, block, or line).
    pub ocr_mode: String,
    /// Argos model data directory.
    pub argos_dir: Option<PathBuf>,
    /// Python interpreter used by the Argos bridge.
    pub argos_python: PathBuf,
    /// Optional external Argos bridge script.
    pub argos_bridge: Option<PathBuf>,
    /// LibreTranslate server base URL.
    pub libretranslate_url: Option<String>,
    /// Translation overlay width in pixels.
    pub overlay_width: u32,
    /// Translation overlay height in pixels.
    pub overlay_height: u32,
    /// Whether translated text should be shown in the overlay.
    pub show_overlay: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            translation_engine: "argos".to_owned(),
            source_language: "en".to_owned(),
            target_language: "fa".to_owned(),
            ocr_languages: vec!["eng".to_owned(), "fas".to_owned()],
            ocr_mode: "auto".to_owned(),
            argos_dir: None,
            argos_python: PathBuf::from("python3"),
            argos_bridge: None,
            libretranslate_url: None,
            overlay_width: 480,
            overlay_height: 160,
            show_overlay: true,
        }
    }
}

impl AppSettings {
    /// Returns the standard user configuration path.
    ///
    /// Uses XDG_CONFIG_HOME/raven-translate/settings.json when XDG_CONFIG_HOME
    /// is absolute, otherwise falls back to HOME/.config/raven-translate/settings.json.
    pub fn default_path() -> io::Result<PathBuf> {
        if let Some(config_home) = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
            && config_home.is_absolute()
        {
            return Ok(config_home
                .join("raven-translate")
                .join("settings.json"));
        }

        let home = env::var_os("HOME").ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "neither an absolute XDG_CONFIG_HOME nor HOME is available",
            )
        })?;

        Ok(PathBuf::from(home)
            .join(".config")
            .join("raven-translate")
            .join("settings.json"))
    }

    /// Loads settings from the standard user configuration path.
    ///
    /// A missing file is treated as an unconfigured installation and returns
    /// the default settings. Malformed or unreadable files return an error.
    pub fn load_default() -> io::Result<Self> {
        Self::load_from(Self::default_path()?)
    }

    /// Saves settings to the standard user configuration path.
    pub fn save_default(&self) -> io::Result<()> {
        self.save_to(Self::default_path()?)
    }

    /// Loads settings from a JSON file.
    ///
    /// A missing file returns defaults. Unknown JSON fields are ignored so
    /// newer configuration files remain forward-compatible.
    pub fn load_from(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let contents = match fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error),
        };

        let settings: Self = serde_json::from_str(&contents)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        settings.validate()?;
        Ok(settings)
    }

    /// Saves settings as formatted JSON, creating parent directories as needed.
    ///
    /// The file is written to a temporary sibling and renamed into place so a
    /// failed write does not leave a partially-written settings file.
    pub fn save_to(&self, path: impl AsRef<Path>) -> io::Result<()> {
        self.validate()?;

        let path = path.as_ref();
        let file_name = path.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "settings path must include a file name",
            )
        })?;
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        fs::create_dir_all(parent)?;

        let json = serde_json::to_vec_pretty(self)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let counter = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temporary_path = parent.join(format!(
            ".{}.{}.{}.tmp",
            file_name.to_string_lossy(),
            std::process::id(),
            counter
        ));

        let write_result = write_atomically(&temporary_path, path, &json);
        if write_result.is_err() {
            let _ = fs::remove_file(&temporary_path);
        }
        write_result
    }

    fn validate(&self) -> io::Result<()> {
        if self.translation_engine.trim().is_empty() {
            return Err(invalid_setting("translation_engine cannot be empty"));
        }
        if self.source_language.trim().is_empty() {
            return Err(invalid_setting("source_language cannot be empty"));
        }
        if self.target_language.trim().is_empty() {
            return Err(invalid_setting("target_language cannot be empty"));
        }
        if self.ocr_languages.is_empty()
            || self.ocr_languages.iter().any(|language| language.trim().is_empty())
        {
            return Err(invalid_setting(
                "ocr_languages must contain at least one non-empty language code",
            ));
        }
        if self.overlay_width == 0 || self.overlay_height == 0 {
            return Err(invalid_setting(
                "overlay dimensions must be greater than zero",
            ));
        }

        Ok(())
    }
}

fn invalid_setting(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn write_atomically(temporary_path: &Path, destination: &Path, contents: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);

    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(temporary_path)?;
    file.write_all(contents)?;
    file.sync_all()?;
    drop(file);

    fs::rename(temporary_path, destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temporary_directory() -> PathBuf {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "raven-settings-test-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn defaults_match_the_current_cli_defaults() {
        let settings = AppSettings::default();

        assert_eq!(settings.translation_engine, "argos");
        assert_eq!(settings.source_language, "en");
        assert_eq!(settings.target_language, "fa");
        assert_eq!(
            settings.ocr_languages,
            vec!["eng".to_owned(), "fas".to_owned()]
        );
        assert_eq!(settings.ocr_mode, "auto");
        assert_eq!(settings.argos_python, PathBuf::from("python3"));
        assert_eq!(settings.overlay_width, 480);
        assert_eq!(settings.overlay_height, 160);
        assert!(settings.show_overlay);
    }

    #[test]
    fn missing_file_returns_default_settings() {
        let directory = temporary_directory();
        let settings = AppSettings::load_from(directory.join("missing.json")).unwrap();

        assert_eq!(settings, AppSettings::default());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn saves_and_loads_settings_with_parent_directory_creation() {
        let directory = temporary_directory();
        let path = directory.join("nested").join("settings.json");
        let mut expected = AppSettings::default();
        expected.translation_engine = "libretranslate".to_owned();
        expected.source_language = "auto".to_owned();
        expected.libretranslate_url = Some("https://translate.example".to_owned());
        expected.overlay_width = 900;
        expected.overlay_height = 500;

        expected.save_to(&path).unwrap();
        let actual = AppSettings::load_from(&path).unwrap();

        assert_eq!(actual, expected);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn malformed_json_returns_invalid_data() {
        let directory = temporary_directory();
        let path = directory.join("settings.json");
        fs::write(&path, "{not valid json").unwrap();

        let error = AppSettings::load_from(&path).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn invalid_dimensions_are_rejected() {
        let directory = temporary_directory();
        let path = directory.join("settings.json");
        fs::write(&path, r#"{"overlay_width":0}"#).unwrap();

        let error = AppSettings::load_from(&path).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn api_keys_are_not_part_of_the_settings_schema() {
        let directory = temporary_directory();
        let path = directory.join("settings.json");
        AppSettings::default().save_to(&path).unwrap();

        let contents = fs::read_to_string(&path).unwrap();

        assert!(!contents.contains("api_key"));
        assert!(!contents.contains("RAVEN_LIBRETRANSLATE_API_KEY"));
        fs::remove_dir_all(directory).unwrap();
    }
}
