use std::{env, path::PathBuf};

use raven_translation::{ArgosEngine, Language, TranslationEngine, TranslationRequest};

const ARGOS_BRIDGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/python/argos_bridge.py");

fn validation_engine() -> ArgosEngine {
    ArgosEngine::new(
        "python3",
        ARGOS_BRIDGE,
        env::temp_dir().join("raven-argos-tests"),
    )
}

fn configured_engine() -> ArgosEngine {
    let python = env::var_os("RAVEN_ARGOS_PYTHON").unwrap_or_else(|| "python3".into());
    let argos_dir = env::var_os("RAVEN_ARGOS_DIR")
        .map(PathBuf::from)
        .expect("set RAVEN_ARGOS_DIR to the Argos data directory");

    ArgosEngine::new(python, ARGOS_BRIDGE, argos_dir)
}

#[test]
fn rejects_empty_input() {
    let engine = validation_engine();
    let request = TranslationRequest::new("", Language::English, Language::Persian);

    let result = futures_executor::block_on(engine.translate(&request));

    assert!(matches!(
        result,
        Err(raven_translation::TranslationError::EmptyInput)
    ));
}

#[test]
fn rejects_automatic_source_language() {
    let engine = validation_engine();
    let request = TranslationRequest::new("Hello world", Language::Auto, Language::Persian);

    let result = futures_executor::block_on(engine.translate(&request));

    assert!(matches!(
        result,
        Err(raven_translation::TranslationError::UnsupportedSourceLanguage)
    ));
}

#[test]
#[ignore = "requires a configured Python environment and installed Argos language model"]
fn translates_english_to_persian() {
    let engine = configured_engine();
    let request = TranslationRequest::new("Hello world", Language::English, Language::Persian);

    let response =
        futures_executor::block_on(engine.translate(&request)).expect("Argos translation failed");

    assert!(!response.translated_text.is_empty());
}

#[test]
#[ignore = "requires a configured Python environment and installed Argos language model"]
fn translates_persian_to_english() {
    let engine = configured_engine();
    let request = TranslationRequest::new(
        "امروز هوا خیلی خوب است.",
        Language::Persian,
        Language::English,
    );

    let response =
        futures_executor::block_on(engine.translate(&request)).expect("Argos translation failed");

    assert!(!response.translated_text.is_empty());
}

#[test]
#[ignore = "requires a configured Python environment; verifies the missing-model error path"]
fn reports_missing_translation_model() {
    let engine = configured_engine();
    let request = TranslationRequest::new(
        "Hello world",
        Language::English,
        Language::Other("xx".into()),
    );

    let result = futures_executor::block_on(engine.translate(&request));

    assert!(matches!(
        result,
        Err(raven_translation::TranslationError::ModelNotInstalled)
    ));
}
