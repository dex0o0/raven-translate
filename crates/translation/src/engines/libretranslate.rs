use crate::{
    Language, TranslationEngine, TranslationError, TranslationRequest, TranslationResponse,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::future::Future;

pub struct LibreTranslateEngine {
    client: Client,
    endpoint: String,
    api_key: Option<String>,
}

impl LibreTranslateEngine {
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            client: Client::new(),
            endpoint: endpoint.into(),
            api_key: None,
        }
    }

    pub fn with_api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    async fn execute(
        &self,
        request: &TranslationRequest,
    ) -> Result<TranslationResponse, TranslationError> {
        let text = request.text.trim();

        if text.is_empty() {
            return Err(TranslationError::EmptyInput);
        }

        let source = request.source_language.code().unwrap_or("auto");

        let target = request
            .target_language
            .code()
            .ok_or(TranslationError::InvalidTargetLanguage)?;

        let payload = LibreTranslateRequest {
            q: text,
            source,
            target,
            format: "text",
            api_key: self.api_key.as_deref(),
        };

        let response = self
            .client
            .post(format!("{}/translate", self.endpoint.trim_end_matches('/')))
            .json(&payload)
            .send()
            .await
            .map_err(|error| TranslationError::EngineUnavailable(error.to_string()))?;

        if !response.status().is_success() {
            return Err(TranslationError::EngineError(format!(
                "LibreTranslate returned HTTP {}",
                response.status()
            )));
        }

        let response: LibreTranslateResponse = response
            .json()
            .await
            .map_err(|error| TranslationError::EngineError(error.to_string()))?;

        let detected_source_language =
            response
                .detected_language
                .map(|detected| match detected.language.as_str() {
                    "en" => Language::English,
                    "fa" => Language::Persian,
                    code => Language::Other(code.to_owned()),
                });

        Ok(TranslationResponse {
            translated_text: response.translated_text,
            detected_source_language,
        })
    }
}

#[derive(Serialize)]
struct LibreTranslateRequest<'a> {
    q: &'a str,
    source: &'a str,
    target: &'a str,
    format: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<&'a str>,
}

#[derive(Deserialize)]
struct LibreTranslateResponse {
    #[serde(rename = "translatedText")]
    translated_text: String,

    #[serde(rename = "detectedLanguage", default)]
    detected_language: Option<LibreTranslateDetectedLanguage>,
}

#[derive(Deserialize)]
struct LibreTranslateDetectedLanguage {
    language: String,
}

impl TranslationEngine for LibreTranslateEngine {
    fn translate(
        &self,
        request: &TranslationRequest,
    ) -> impl Future<Output = Result<TranslationResponse, TranslationError>> + Send {
        async move { self.execute(request).await }
    }

    fn name(&self) -> &'static str {
        "LibreTranslate"
    }
}
