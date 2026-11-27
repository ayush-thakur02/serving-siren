// SPDX-License-Identifier: MIT
//! JSON round-trip tests.

use serving_siren::json::JsonValue;

#[test]
fn parses_nested_values() {
    let value = JsonValue::parse(r#"{"input":[1,2.5,-3],"nested":{"ok":true}}"#).unwrap();
    assert_eq!(value.get("nested").unwrap().get("ok"), Some(&JsonValue::Bool(true)));
    let rendered = value.render();
    assert_eq!(JsonValue::parse(&rendered).unwrap(), value);
}

#[test]
fn rejects_invalid_json() {
    assert!(JsonValue::parse("").is_err());
    assert!(JsonValue::parse("[1,]").is_err());
    assert!(JsonValue::parse("{\"a\":}").is_err());
}

#[test]
fn escapes_strings() {
    let value = JsonValue::String("a\"b\\c".to_string());
    assert_eq!(value.render(), "\"a\\\"b\\\\c\"");
}
