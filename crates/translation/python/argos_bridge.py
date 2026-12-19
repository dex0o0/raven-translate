import json
import sys

import argostranslate.translate


def translate(data: dict) -> dict:
    text = data.get("text", "").strip()
    source = data.get("source_language")
    target = data.get("target_language")

    if not text:
        raise ValueError("empty_input")

    if not source or not target:
        raise ValueError("invalid_language")

    if source == "auto":
        raise ValueError("unsupported_source_language")

    languages = {
        language.code: language
        for language in argostranslate.translate.get_installed_languages()
    }

    source_language = languages.get(source)
    target_language = languages.get(target)

    if source_language is None or target_language is None:
        raise LookupError("model_not_installed")

    translation = source_language.get_translation(target_language)

    if translation is None:
        raise LookupError("model_not_installed")

    translated_text = translation.translate(text)

    return {
        "translated_text": translated_text,
        "detected_source_language": source,
    }


def main():
    try:
        request = json.load(sys.stdin)
        response = translate(request)

    except ValueError as error:
        response = {
            "error": "invalid_request",
            "message": str(error),
        }
        print(json.dumps(response, ensure_ascii=False))
        sys.exit(1)

    except LookupError as error:
        response = {
            "error": "model_not_installed",
            "message": str(error),
        }
        print(json.dumps(response, ensure_ascii=False))
        sys.exit(1)

    except Exception as error:
        response = {
            "error": "engine_error",
            "message": str(error),
        }
        print(json.dumps(response, ensure_ascii=False))
        sys.exit(1)

    print(json.dumps(response, ensure_ascii=False))


if __name__ == "__main__":
    main()
