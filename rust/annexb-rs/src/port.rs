//! The Rust port of `src/Voip/baileys-voip/dist/annexb.js`.
//!
//! The streaming `AnnexBSplitter` stays in JavaScript; this crate ports the byte-level
//! helpers that split, join and describe H.264 Annex-B NAL units.

#![forbid(unsafe_code)]

use crate::js;
use serde_json::{Value, json};

const START_CODE: [u8; 3] = [0, 0, 1];
const LONG_START_CODE: [u8; 4] = [0, 0, 0, 1];

fn marker_bytes(value: &Value) -> Option<Vec<u8>> {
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
        Value::String(text) => parse_js_number(text),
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

fn parse_js_number(text: &str) -> f64 {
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

fn to_int32(value: f64) -> i32 {
    if !value.is_finite() || value == 0.0 {
        return 0;
    }
    let lifted = value.trunc().rem_euclid(4_294_967_296.0);
    lifted as u32 as i32
}

fn index_zero(value: &Value) -> Result<f64, String> {
    if value.is_null() {
        return Err("TypeError: Cannot read properties of null (reading '0')".into());
    }
    if js::is_undefined(value) {
        return Err("TypeError: Cannot read properties of undefined (reading '0')".into());
    }
    if let Some(bytes) = marker_bytes(value) {
        return Ok(bytes.first().map_or(0.0, |byte| *byte as f64));
    }
    let item = match value {
        Value::Array(items) => items.first(),
        Value::String(text) => {
            let unit = text.encode_utf16().next();
            return Ok(match unit {
                Some(unit) => js_to_number(&js::utf16_string(&[unit])),
                None => 0.0,
            });
        }
        Value::Object(map) => map.get("0"),
        _ => None,
    };
    Ok(match item {
        None | Some(Value::Null) => 0.0,
        Some(item) => js_to_number(item),
    })
}

fn nal_type_of(value: &Value) -> Result<f64, String> {
    Ok((to_int32(index_zero(value)?) & 0x1f) as f64)
}

fn find_start_code(bytes: &[u8], from: usize) -> Option<usize> {
    if bytes.len() < START_CODE.len() || from > bytes.len() - START_CODE.len() {
        return None;
    }
    (from..=bytes.len() - START_CODE.len()).find(|&index| bytes[index..index + 3] == START_CODE)
}

fn trim_trailing_zeros(mut slice: &[u8]) -> &[u8] {
    while let Some((&0, rest)) = slice.split_last() {
        slice = rest;
    }
    slice
}

/// Port of `nalType` (`src/Voip/baileys-voip/dist/annexb.js:23`).
pub fn nal_type(nal: serde_json::Value) -> Result<f64, String> {
    nal_type_of(&nal)
}

/// Port of `splitNalUnits` (`src/Voip/baileys-voip/dist/annexb.js:44`).
pub fn split_nal_units(data: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
    let Some(bytes) = marker_bytes(&data) else {
        if data.is_null() {
            return Err("TypeError: Cannot read properties of null (reading 'buffer')".into());
        }
        return Err("TypeError: The first argument must be of type string or an instance of Buffer, ArrayBuffer, or Array or an Array-like Object. Received undefined".into());
    };
    let mut nals = Vec::new();
    let mut start = find_start_code(&bytes, 0);
    while let Some(at) = start {
        let payload = at + START_CODE.len();
        let next = find_start_code(&bytes, payload);
        let end = next.unwrap_or(bytes.len());
        let nal = trim_trailing_zeros(&bytes[payload..end]);
        if !nal.is_empty() {
            nals.push(json!({ "$buffer": nal }));
        }
        start = next;
    }
    Ok(nals)
}

/// Port of `joinNalUnits` (`src/Voip/baileys-voip/dist/annexb.js:59`).
pub fn join_nal_units(nals: Vec<serde_json::Value>) -> Result<serde_json::Value, String> {
    let mut out = Vec::new();
    for nal in nals {
        let Some(bytes) = marker_bytes(&nal) else {
            return Err(
                "TypeError: The \"list\" argument must be an instance of Buffer or Uint8Array"
                    .into(),
            );
        };
        out.extend_from_slice(&LONG_START_CODE);
        out.extend_from_slice(&bytes);
    }
    Ok(json!({ "$buffer": out }))
}

fn sps_length(sps: &Value) -> Option<f64> {
    if let Some(bytes) = marker_bytes(sps) {
        return Some(bytes.len() as f64);
    }
    match sps {
        Value::Array(items) => Some(items.len() as f64),
        Value::String(text) => Some(text.encode_utf16().count() as f64),
        Value::Object(map) => map.get("length").map(js_to_number),
        _ => None,
    }
}

fn sps_at(sps: &Value, index: usize) -> Option<Value> {
    if let Some(bytes) = marker_bytes(sps) {
        return bytes.get(index).map(|byte| Value::from(*byte));
    }
    match sps {
        Value::Array(items) => items.get(index).cloned(),
        Value::String(text) => {
            let unit = text.encode_utf16().nth(index)?;
            Some(js::utf16_string(&[unit]))
        }
        Value::Object(map) => map.get(&index.to_string()).cloned(),
        _ => None,
    }
}

fn js_hex(value: Option<Value>) -> Result<String, String> {
    let text = match value {
        None | Some(Value::Null) => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'toString')".into(),
            );
        }
        Some(Value::String(text)) => text,
        Some(Value::Number(number)) => number_to_hex(number.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Object(map)) if map.len() == 1 && map.contains_key("$undefined") => {
            return Err(
                "TypeError: Cannot read properties of undefined (reading 'toString')".into(),
            );
        }
        Some(_) => "[object Object]".to_string(),
    };
    let upper = text.to_uppercase();
    let length = upper.chars().count();
    if length >= 2 {
        Ok(upper)
    } else {
        Ok(format!("{}{}", "0".repeat(2 - length), upper))
    }
}

fn number_to_hex(value: f64) -> String {
    if !value.is_finite() {
        return js::number_to_string(value);
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    let abs = value.abs();
    let integer = abs.trunc();
    let mut out = format!("{:x}", integer as u128);
    let mut fraction = abs - integer;
    if fraction != 0.0 {
        out.push('.');
        let mut digits = 0;
        while fraction != 0.0 && digits < 20 {
            fraction *= 16.0;
            let digit = fraction.trunc() as u32;
            out.push(std::char::from_digit(digit, 16).unwrap_or('0'));
            fraction -= digit as f64;
            digits += 1;
        }
    }
    format!("{sign}{out}")
}

/// Port of `spsCodec` (`src/Voip/baileys-voip/dist/annexb.js:190`).
pub fn sps_codec(sps: serde_json::Value) -> Result<serde_json::Value, String> {
    let nal_type = nal_type_of(&sps)?;
    let length = sps_length(&sps);
    if nal_type != 7.0 || length.is_some_and(|length| length < 4.0) {
        return Err("Error: Not an SPS NAL unit".into());
    }
    let profile = sps_at(&sps, 1);
    let constraints = sps_at(&sps, 2);
    let level = sps_at(&sps, 3);
    let codec = format!(
        "avc1.{}{}{}",
        js_hex(profile.clone())?,
        js_hex(constraints.clone())?,
        js_hex(level.clone())?
    );
    let value = |item: Option<Value>| item.unwrap_or_else(js::undefined);
    Ok(json!({
        "profile": value(profile),
        "constraints": value(constraints),
        "level": value(level),
        "codec": codec,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_joins_annexb() {
        let data =
            json!({"$bytes": [0, 0, 0, 1, 103, 66, 0, 31, 0, 0, 1, 104, 206, 0, 0, 1, 101, 136]});
        let nals = split_nal_units(data).unwrap();
        assert_eq!(
            nals,
            vec![
                json!({"$buffer": [103, 66, 0, 31]}),
                json!({"$buffer": [104, 206]}),
                json!({"$buffer": [101, 136]}),
            ]
        );
        assert_eq!(
            join_nal_units(nals).unwrap(),
            json!({"$buffer": [0, 0, 0, 1, 103, 66, 0, 31, 0, 0, 0, 1, 104, 206, 0, 0, 0, 1, 101, 136]})
        );
    }

    #[test]
    fn sps_codec_reads_profile_constraints_level() {
        assert_eq!(nal_type(json!({"$bytes": [103]})).unwrap(), 7.0);
        assert_eq!(
            sps_codec(json!({"$bytes": [103, 100, 0, 40]})).unwrap(),
            json!({"profile": 100, "constraints": 0, "level": 40, "codec": "avc1.640028"})
        );
        assert_eq!(
            sps_codec(json!({"$bytes": [103]})).unwrap_err(),
            "Error: Not an SPS NAL unit"
        );
    }
}
