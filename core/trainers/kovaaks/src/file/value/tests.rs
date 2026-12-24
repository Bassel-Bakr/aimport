//! Tests for JSON values.

use super::*;

/// Reads a value, which must be valid.
fn read(text: &str) -> Value<'_> {
    serde_json::from_str(text).expect("the text is valid")
}

/// Each kind of value is only what it is, and anything else is missing.
#[test]
fn values_have_one_kind() {
    let value = read(r#"{"a":null,"b":true,"c":3,"d":-3,"e":2.0,"f":"x","g":[1,"y"]}"#);
    for (name, flag, number, whole, text, items) in [
        ("a", None, None, None, None, 0),
        ("b", Some(true), None, None, None, 0),
        ("c", None, Some(3.0), Some(3), None, 0),
        ("d", None, Some(-3.0), None, None, 0),
        ("e", None, Some(2.0), None, None, 0),
        ("f", None, None, None, Some("x"), 0),
        ("g", None, None, None, None, 2),
        ("h", None, None, None, None, 0),
    ] {
        let value = &value[name];
        assert_eq!(value.as_bool(), flag, "{name}");
        assert_eq!(value.as_f64(), number, "{name}");
        assert_eq!(value.as_u64(), whole, "{name}");
        assert_eq!(value.as_str(), text, "{name}");
        assert_eq!(value.items().len(), items, "{name}");
    }
    assert_eq!(value["f"]["f"], Value::Null);
}

/// Only texts with escapes are copied, in names and in values.
#[test]
fn texts_are_borrowed() {
    let is_borrowed = |text: &Cow<str>| matches!(text, Cow::Borrowed(_));
    let Value::Object(fields) = read(r#"{"é":"ż","\u0061":"\n"}"#) else {
        panic!("it is an object");
    };
    let [(plain, Value::Text(text)), (escaped, Value::Text(line))] = &fields[..] else {
        panic!("it has two texts");
    };
    assert!(is_borrowed(plain) && is_borrowed(text));
    assert!(!is_borrowed(escaped) && !is_borrowed(line));
    assert_eq!((&**escaped, &**line), ("a", "\n"));
}

/// The last of several fields with the same name counts.
#[test]
fn last_field_counts() {
    assert_eq!(read(r#"{"a":1,"b":2,"a":3}"#)["a"].as_u64(), Some(3));
}
