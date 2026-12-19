use std::{future::Future, path::PathBuf, process::Command};

use serde::{Deserialize, Serialize};

use crate::{
    Language, TranslationEngine, TranslationError, TranslationRequest, TranslationResponse,
};

#[derive(Serialize)]
struct ArgosRequest<'a> {
    text: &'a str,
    source_language: &'a str,
    target_language: &'a str,
}

#[derive(Deserialize)]
struct ArgosResponse {
    translated_text: Option<String>,
    detected_source_language: Option<String>,
    error: Option<String>,
    message: Option<String>,
}

pub struct ArgosEngine {
    python: PathBuf,
    bridge: PathBuf,
    data_dir: PathBuf,
    cache_dir: PathBuf,
    config_dir: PathBuf,
}

impl ArgosEngine {
    pub fn new(
        python: impl Into<PathBuf>,
        bridge: impl Into<PathBuf>,
        argos_dir: impl Into<PathBuf>,
    ) -> Self {
        let argos_dir = argos_dir.into();

        Self {
            python: python.into(),
            bridge: bridge.into(),
            data_dir: argos_dir.join("data"),
            cache_dir: argos_dir.join("cache"),
            config_dir: argos_dir.join("config"),
        }
    }

    fn execute(
        &self,
        request: &TranslationRequest,
    ) -> Result<TranslationResponse, TranslationError> {
        let text = request.text.trim();

        if text.is_empty() {
            return Err(TranslationError::EmptyInput);
        }

        let source = request
            .source_language
            .code()
            .ok_or(TranslationError::UnsupportedSourceLanguage)?;

        let target = request
            .target_language
            .code()
            .ok_or(TranslationError::InvalidTargetLanguage)?;

        let payload = ArgosRequest {
            text,
            source_language: source,
            target_language: target,
        };

        let input = serde_json::to_vec(&payload)
            .map_err(|error| TranslationError::EngineError(error.to_string()))?;

        let mut child = Command::new(&self.python)
            .arg(&self.bridge)
            .env("XDG_DATA_HOME", &self.data_dir)
            .env("XDG_CACHE_HOME", &self.cache_dir)
            .env("XDG_CONFIG_HOME", &self.config_dir)
            .env("PYTHONUTF8", "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|error| {
                TranslationError::EngineUnavailable(format!("Failed to start Python: {error}"))
            })?;
        {
            use std::io::Write;

            let mut stdin = child.stdin.take().ok_or_else(|| {
                TranslationError::EngineUnavailable("Failed to open Python stdin".into())
            })?;

            stdin.write_all(&input).map_err(|error| {
                TranslationError::EngineError(format!("Failed to send request to Python: {error}"))
            })?;
        }

        let output = child.wait_with_output().map_err(|error| {
            TranslationError::EngineError(format!("Failed to wait for Python process: {error}"))
        })?;

        let response: ArgosResponse = serde_json::from_slice(&output.stdout).map_err(|error| {
            TranslationError::EngineError(format!(
                "Invalid Argos response: {error}; stderr: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        })?;

        if !output.status.success() && response.error.is_none() {
            return Err(TranslationError::EngineUnavailable(format!(
                "Python bridge failed ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }

        if let Some(error) = response.error {
            let message = response.message.unwrap_or_default();

            return Err(match error.as_str() {
                "model_not_installed" => TranslationError::ModelNotInstalled,

                "invalid_request" => {
                    TranslationError::EngineError(format!("Invalid Argos request: {message}"))
                }

                _ => TranslationError::EngineError(format!(
                    "Argos engine error ({error}): {message}"
                )),
            });
        }

        let translated_text = response
            .translated_text
            .ok_or_else(|| TranslationError::EngineError("Missing translated text".into()))?;

        let detected_source_language =
            response
                .detected_source_language
                .map(|code| match code.as_str() {
                    "en" => Language::English,
                    "fa" => Language::Persian,
                    _ => Language::Other(code),
                });

        Ok(TranslationResponse {
            translated_text,
            detected_source_language,
        })
    }
}

impl TranslationEngine for ArgosEngine {
    #[allow(clippy::manual_async_fn)]
    fn translate(
        &self,
        request: &TranslationRequest,
    ) -> impl Future<Output = Result<TranslationResponse, TranslationError>> + Send {
        async move { self.execute(request) }
    }

    fn name(&self) -> &'static str {
        "Argos Translate"
    }
}
