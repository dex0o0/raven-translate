# Translation engines

The `raven-translation` crate provides a backend-independent interface for translating text.

## Shared API

- `Language`: `Auto`, `English`, `Persian`, or `Other(String)`.
- `TranslationRequest`: input text plus source and target languages.
- `TranslationResponse`: translated text and optional detected source language.
- `TranslationError`: input, language, model, availability, and backend errors.
- `TranslationEngine`: common trait implemented by each backend.

A request can be constructed with:

```rust
use raven_translation::{Language, TranslationRequest};

let request = TranslationRequest::new(
    "Hello world",
    Language::English,
    Language::Persian,
);
```

## Argos Translate (offline)

`ArgosEngine` runs the Python bridge at `crates/translation/python/argos_bridge.py`. Its constructor accepts:

1. The Python interpreter path.
2. The bridge script path.
3. An Argos data root. The engine uses `data`, `cache`, and `config` subdirectories beneath this root.

```rust
use raven_translation::{ArgosEngine, Language, TranslationEngine, TranslationRequest};

let engine = ArgosEngine::new(
    "python3",
    "crates/translation/python/argos_bridge.py",
    "/path/to/argos-data",
);
let request = TranslationRequest::new(
    "Hello world",
    Language::English,
    Language::Persian,
);

// Call engine.translate(&request) from an async context.
```

The Python environment must have `argostranslate` installed, and the requested source-to-target model must be installed. The current bridge expects explicit source and target language codes; automatic source detection is not supported by the Argos bridge.

The bridge communicates using JSON over stdin/stdout. Keep diagnostic output on stderr so stdout remains a machine-readable response.

## LibreTranslate (online)

`LibreTranslateEngine::new(endpoint)` creates an HTTP backend. Use `with_api_key` when the server requires an API key.

```rust
use raven_translation::engines::LibreTranslateEngine;

let engine = LibreTranslateEngine::new("https://translate.example");
let authenticated = engine.with_api_key("your-api-key");
```

The endpoint should be the server base URL; the engine sends requests to its `/translate` route. The server must be reachable and support the LibreTranslate request/response format.

## Operational notes

- Argos is local after the language model is installed; first-time model installation is managed outside this crate.
- LibreTranslate requires network access to the configured server.
- Do not hard-code API keys in source code or commit them to the repository.
- Both engines reject empty input and require a concrete target language.
- Translation engine calls are asynchronous through the shared trait.


## Capture → OCR → translation pipeline

`raven-core` exposes an end-to-end region workflow through
`translate_region` and `translate_region_with_config`. The request keeps
Tesseract's recognition languages separate from the translation source and
target languages:

```rust
use raven_core::{
    Language, OcrLanguage, RegionTranslationRequest, translate_region,
    ArgosEngine,
};

let request = RegionTranslationRequest::new(
    vec![OcrLanguage::English, OcrLanguage::Persian],
    Language::English,
    Language::Persian,
);

let engine = ArgosEngine::new(
    "python3",
    "crates/translation/python/argos_bridge.py",
    "/path/to/argos-data",
);

// From an async context:
// let result = translate_region(&engine, &request).await?;
// println!("OCR: {}", result.recognized_text);
// println!("Translation: {}", result.translation.translated_text);
```

Both translation languages are caller-configurable. Use `Language::Auto` as
the source only with a backend that supports automatic detection; Argos
currently requires an explicit source language. The configurable variant also
accepts custom `CaptureConfig` and `OcrConfig` values, which is useful for
custom executable paths and tests.
