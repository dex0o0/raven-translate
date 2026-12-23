#![cfg(unix)]

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use futures_executor::block_on;
use raven_translation::{
    ArgosEngine, Language, TranslationEngine, TranslationError, TranslationRequest,
};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn engine_with_response(response: &str) -> (ArgosEngine, PathBuf) {
    let directory = std::env::temp_dir().join(format!(
        "raven-argos-mock-{}-{}",
        std::process::id(),
        TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&directory).unwrap();

    let python = directory.join("python");
    let script = format!(
        "#!/bin/sh\ncat >/dev/null\nprintf '%s\\n' '{}'\n",
        response.replace('\'', "'\\''")
    );
    fs::write(&python, script).unwrap();

    let mut permissions = fs::metadata(&python).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&python, permissions).unwrap();

    let engine = ArgosEngine::new(&python, directory.join("bridge.py"), &directory);
    (engine, directory)
}

#[test]
fn parses_bridge_translation_response() {
    let (engine, directory) = engine_with_response(
        r#"{"translated_text":"سلام دنیا","detected_source_language":"en"}"#,
    );
    let request = TranslationRequest::new("Hello world", Language::English, Language::Persian);

    let result = block_on(engine.translate(&request));
    let _ = fs::remove_dir_all(directory);

    let response = result.unwrap();
    assert_eq!(response.translated_text, "سلام دنیا");
    assert_eq!(response.detected_source_language, Some(Language::English));
}

#[test]
fn maps_missing_model_error() {
    let (engine, directory) = engine_with_response(
        r#"{"error":"model_not_installed","message":"en -> xx"}"#,
    );
    let request = TranslationRequest::new(
        "Hello world",
        Language::English,
        Language::Other("xx".into()),
    );

    let result = block_on(engine.translate(&request));
    let _ = fs::remove_dir_all(directory);

    assert!(matches!(result, Err(TranslationError::ModelNotInstalled)));
}
