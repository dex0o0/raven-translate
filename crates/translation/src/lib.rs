pub mod engines;
pub use engines::{ArgosEngine, LibreTranslateEngine};
use std::fmt;
use std::future::Future;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Language {
    Auto,
    English,
    Persian,
    Other(String),
}

impl Language {
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Auto => None,
            Self::English => Some("en"),
            Self::Persian => Some("fa"),
            Self::Other(code) => Some(code),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TranslationRequest {
    pub text: String,
    pub source_language: Language,
    pub target_language: Language,
}

impl TranslationRequest {
    pub fn new(
        text: impl Into<String>,
        source_language: Language,
        target_language: Language,
    ) -> Self {
        Self {
            text: text.into(),
            source_language,
            target_language,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationResponse {
    pub translated_text: String,
    pub detected_source_language: Option<Language>,
}

#[derive(Debug)]
pub enum TranslationError {
    EmptyInput,
    InvalidTargetLanguage,
    UnsupportedSourceLanguage,
    ModelNotInstalled,
    EngineUnavailable(String),
    EngineError(String),
}

impl fmt::Display for TranslationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "Translation input cannot be empty"),
            Self::InvalidTargetLanguage => {
                write!(f, "Target language cannot be Auto")
            }
            Self::UnsupportedSourceLanguage => {
                write!(f, "Source language is not supported by this engine")
            }
            Self::ModelNotInstalled => {
                write!(f, "Translation model is not installed")
            }
            Self::EngineUnavailable(error) => {
                write!(f, "Translation engine is unavailable: {error}")
            }
            Self::EngineError(error) => {
                write!(f, "Translation engine error: {error}")
            }
        }
    }
}

impl std::error::Error for TranslationError {}

pub trait TranslationEngine: Send + Sync {
    fn translate(
        &self,
        request: &TranslationRequest,
    ) -> impl Future<Output = Result<TranslationResponse, TranslationError>> + Send;

    fn name(&self) -> &'static str;
}
