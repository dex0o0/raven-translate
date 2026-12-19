use raven_translation::{ArgosEngine, Language, TranslationEngine, TranslationRequest};

#[test]
fn translates_english_to_persian() {
    let engine = ArgosEngine::new(
        "/run/media/dex/NewVolume/raven-translate/python/venv-light/bin/python",
        concat!(env!("CARGO_MANIFEST_DIR"), "/python/argos_bridge.py"),
        "/run/media/dex/NewVolume/raven-translate/argos",
    );

    let request = TranslationRequest::new("Hello world", Language::English, Language::Persian);

    let response =
        futures_executor::block_on(engine.translate(&request)).expect("Argos translation failed");

    assert!(!response.translated_text.is_empty());

    println!("Translation: {}", response.translated_text);
}

#[test]
fn translates_persian_to_english() {
    let engine = ArgosEngine::new(
        "/run/media/dex/NewVolume/raven-translate/python/venv-light/bin/python",
        concat!(env!("CARGO_MANIFEST_DIR"), "/python/argos_bridge.py"),
        "/run/media/dex/NewVolume/raven-translate/argos",
    );

    let request = TranslationRequest::new(
        "امروز هوا خیلی خوب است.",
        Language::Persian,
        Language::English,
    );

    let response =
        futures_executor::block_on(engine.translate(&request)).expect("Argos translation failed");

    assert!(!response.translated_text.is_empty());

    println!("Translation: {}", response.translated_text);
}

#[test]
fn rejects_empty_input() {
    let engine = ArgosEngine::new(
        "/run/media/dex/NewVolume/raven-translate/python/venv-light/bin/python",
        concat!(env!("CARGO_MANIFEST_DIR"), "/python/argos_bridge.py"),
        "/run/media/dex/NewVolume/raven-translate/argos",
    );

    let request = TranslationRequest::new("", Language::English, Language::Persian);

    let result = futures_executor::block_on(engine.translate(&request));

    assert!(matches!(
        result,
        Err(raven_translation::TranslationError::EmptyInput)
    ));
}

#[test]
fn rejects_automatic_source_language() {
    let engine = ArgosEngine::new(
        "/run/media/dex/NewVolume/raven-translate/python/venv-light/bin/python",
        concat!(env!("CARGO_MANIFEST_DIR"), "/python/argos_bridge.py"),
        "/run/media/dex/NewVolume/raven-translate/argos",
    );

    let request = TranslationRequest::new("Hello world", Language::Auto, Language::Persian);

    let result = futures_executor::block_on(engine.translate(&request));

    assert!(matches!(
        result,
        Err(raven_translation::TranslationError::UnsupportedSourceLanguage)
    ));
}

#[test]
fn reports_missing_translation_model() {
    let engine = ArgosEngine::new(
        "/run/media/dex/NewVolume/raven-translate/python/venv-light/bin/python",
        concat!(env!("CARGO_MANIFEST_DIR"), "/python/argos_bridge.py"),
        "/run/media/dex/NewVolume/raven-translate/argos",
    );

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
