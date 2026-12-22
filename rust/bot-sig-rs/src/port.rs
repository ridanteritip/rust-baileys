//! The Rust port of `src/MessageBuilder/bot-signature.js`.
//!
//! `constructSignaturePayload` is pure byte assembly. The X.509 chain check stays in
//! JavaScript because it uses Node's `crypto.X509Certificate`.

#![forbid(unsafe_code)]

use crate::js;
use serde_json::{Value, json};

const BOT_SIGNATURE_VERSION: &str = "1";

fn bytes_marker(value: &Value) -> Option<Vec<u8>> {
    let obj = value.as_object()?;
    if obj.len() != 1 {
        return None;
    }
    let items = obj
        .get("$bytes")
        .or_else(|| obj.get("$buffer"))?
        .as_array()?;
    Some(
        items
            .iter()
            .map(|item| item.as_u64().unwrap_or(0) as u8)
            .collect(),
    )
}

fn type_error() -> String {
    "TypeError: The first argument must be of type string or an instance of Buffer, ArrayBuffer, or Array or an Array-like Object. Received undefined".into()
}

fn js_string_to_number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    match trimmed {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix("0x") {
        return u128::from_str_radix(hex, 16)
            .map(|value| value as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(bin) = lower.strip_prefix("0b") {
        return u128::from_str_radix(bin, 2)
            .map(|value| value as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(oct) = lower.strip_prefix("0o") {
        return u128::from_str_radix(oct, 8)
            .map(|value| value as f64)
            .unwrap_or(f64::NAN);
    }
    if lower == "inf" || lower == "infinity" || lower == "nan" {
        return f64::NAN;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

fn js_to_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(flag) => {
            if *flag {
                1.0
            } else {
                0.0
            }
        }
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        Value::String(text) => js_string_to_number(text),
        Value::Array(items) => {
            if items.is_empty() {
                0.0
            } else if items.len() == 1 {
                js_to_number(&items[0])
            } else {
                f64::NAN
            }
        }
        Value::Object(map) => {
            if map.len() == 1 && map.contains_key("$undefined") {
                f64::NAN
            } else if let Some(text) = map.get("$num").and_then(Value::as_str) {
                match text {
                    "NaN" => f64::NAN,
                    "Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    "-0" => -0.0,
                    other => other.parse::<f64>().unwrap_or(f64::NAN),
                }
            } else {
                f64::NAN
            }
        }
    }
}

fn to_u8(value: f64) -> u8 {
    if !value.is_finite() {
        return 0;
    }
    value.trunc().rem_euclid(256.0) as u8
}

fn utf16_text(value: &Value) -> Option<String> {
    let map = value.as_object()?;
    if map.len() != 1 || !map.contains_key("$utf16") {
        return None;
    }
    js::string_units(value).map(|units| String::from_utf16_lossy(&units))
}

fn js_to_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => js::number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_to_string(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(value @ Value::Object(_)) => {
            if js::is_undefined(value) {
                "undefined".to_string()
            } else if let Some(text) = utf16_text(value) {
                text
            } else if let Some(text) = value
                .as_object()
                .and_then(|map| map.get("$num"))
                .and_then(Value::as_str)
            {
                text.to_string()
            } else {
                "[object Object]".to_string()
            }
        }
    }
}

fn buffer_from(value: &Value) -> Result<Vec<u8>, String> {
    if let Some(bytes) = bytes_marker(value) {
        return Ok(bytes);
    }
    match value {
        Value::String(text) => Ok(text.as_bytes().to_vec()),
        Value::Array(items) => Ok(items.iter().map(|item| to_u8(js_to_number(item))).collect()),
        Value::Object(_) => {
            if let Some(text) = utf16_text(value) {
                Ok(text.into_bytes())
            } else {
                Err(type_error())
            }
        }
        _ => Err(type_error()),
    }
}

/// Port of `constructSignaturePayload` (`src/MessageBuilder/bot-signature.js:36`).
pub fn construct_signature_payload(arg0: serde_json::Value) -> Result<serde_json::Value, String> {
    if arg0.is_null() {
        return Err(
            "TypeError: Cannot destructure property 'botFbid' of 'object null' as it is null."
                .into(),
        );
    }
    if js::is_undefined(&arg0) {
        return Err(
            "TypeError: Cannot destructure property 'botFbid' of 'undefined' as it is undefined."
                .into(),
        );
    }
    let map = arg0.as_object();
    let get = |name: &str| map.and_then(|fields| fields.get(name));
    let version = match get("version") {
        None => BOT_SIGNATURE_VERSION.as_bytes().to_vec(),
        Some(value) if js::is_undefined(value) => BOT_SIGNATURE_VERSION.as_bytes().to_vec(),
        Some(value) => buffer_from(value)?,
    };
    let mut out = version;
    out.extend_from_slice(js_to_string(get("botFbid")).as_bytes());
    let Some(digest) = get("messageDigest") else {
        return Err(type_error());
    };
    out.extend_from_slice(&buffer_from(digest)?);
    Ok(json!({ "$buffer": out }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_signature_payload() {
        assert_eq!(
            construct_signature_payload(json!({
                "botFbid": "12345@bot",
                "messageDigest": {"$bytes": [1, 2, 3]}
            }))
            .unwrap(),
            json!({"$buffer": [49, 49, 50, 51, 52, 53, 64, 98, 111, 116, 1, 2, 3]})
        );
        assert_eq!(
            construct_signature_payload(json!({
                "botFbid": "12345@bot",
                "messageDigest": "abc",
                "version": "2"
            }))
            .unwrap(),
            json!({"$buffer": [50, 49, 50, 51, 52, 53, 64, 98, 111, 116, 97, 98, 99]})
        );
        assert_eq!(
            construct_signature_payload(json!({
                "botFbid": "hello",
                "messageDigest": ["a", 1],
                "version": "HELLO"
            }))
            .unwrap(),
            json!({"$buffer": [72, 69, 76, 76, 79, 104, 101, 108, 108, 111, 0, 1]})
        );
    }
}
