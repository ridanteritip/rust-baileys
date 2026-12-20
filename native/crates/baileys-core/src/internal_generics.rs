//! Port subset murni dari `src/internal/generics.js`.
//! (Yang butuh random/proto/network tetap di JS: generateMessageID*, fetchLatest*, encodeWAMessage, dsb.)

use serde_json::Value;

use crate::wabinary::{Content, Node};

pub const UNEXPECTED_SERVER_CODE_TEXT: &str = "Unexpected server response: ";

pub fn js_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().map(|value| value != 0.0).unwrap_or(true),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `+text` versi JS untuk string numerik sederhana (dipakai `getCodeFromWSError`).
pub fn js_to_number_str(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    match trimmed {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

pub fn get_key_author(key: &Value, me_id: &str) -> String {
    let Some(object) = key.as_object() else {
        return String::new();
    };
    if object.get("fromMe").is_some_and(js_truthy) {
        return me_id.to_string();
    }
    for field in ["participantAlt", "remoteJidAlt", "participant", "remoteJid"] {
        if let Some(value) = object.get(field) {
            if js_truthy(value) {
                return match value {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
            }
        }
    }
    String::new()
}

pub fn is_string_null_or_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        _ => false,
    }
}

pub fn unpad_random_max16(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.is_empty() {
        return Err("unpadPkcs7 given empty bytes".to_string());
    }
    let pad = bytes[bytes.len() - 1] as usize;
    if pad > bytes.len() {
        return Err(format!(
            "unpad given {} bytes, but pad is {}",
            bytes.len(),
            pad
        ));
    }
    Ok(bytes[..bytes.len() - pad].to_vec())
}

pub fn to_uint32(value: f64) -> u32 {
    if !value.is_finite() || value == 0.0 {
        return 0;
    }
    value.trunc().rem_euclid(4294967296.0) as u32
}

pub fn to_int32(value: f64) -> i32 {
    let unsigned = to_uint32(value);
    if unsigned >= 2147483648 {
        (unsigned as i64 - 4294967296) as i32
    } else {
        unsigned as i32
    }
}

pub fn encode_big_endian(value: f64, length: usize) -> Vec<u8> {
    let mut rest = to_uint32(value);
    let mut out = vec![0u8; length];
    for index in (0..length).rev() {
        out[index] = (rest & 255) as u8;
        rest >>= 8;
    }
    out
}

pub fn unix_timestamp_seconds(millis: f64) -> i32 {
    to_int32((millis / 1000.0).trunc())
}

pub fn get_status_from_receipt_type(receipt_type: Option<&str>) -> Option<u32> {
    match receipt_type {
        None => Some(3), // DELIVERY_ACK
        Some("sender") => Some(2),
        Some("played") => Some(5),
        Some("read") | Some("read-self") => Some(4),
        Some(_) => None,
    }
}

pub fn get_call_status_from_node(tag: &str, reason: Option<&str>) -> &'static str {
    match tag {
        "offer" | "offer_notice" => "offer",
        "terminate" => {
            if reason == Some("timeout") {
                "timeout"
            } else {
                "terminate"
            }
        }
        "preaccept" => "preaccept",
        "transport" => "transport",
        "relaylatency" => "relaylatency",
        "reject" => "reject",
        "accept" => "accept",
        _ => "ringing",
    }
}

pub fn get_code_from_ws_error(message: Option<&str>, code: Option<&str>) -> i32 {
    let mut status_code = 500;
    let mut handled = false;
    if let Some(message) = message {
        if let Some(position) = message.find(UNEXPECTED_SERVER_CODE_TEXT) {
            handled = true;
            let parsed = js_to_number_str(&message[position + UNEXPECTED_SERVER_CODE_TEXT.len()..]);
            if !parsed.is_nan() && parsed >= 400.0 {
                status_code = to_int32(parsed);
            }
        }
    }
    if !handled {
        let starts_with_e = code.is_some_and(|code| code.starts_with('E'));
        let timed_out = message.is_some_and(|message| message.contains("timed out"));
        if starts_with_e || timed_out {
            status_code = 408;
        }
    }
    status_code
}

pub fn is_wa_business_platform(platform: &str) -> bool {
    platform == "smbi" || platform == "smba"
}

const CROCKFORD_CHARACTERS: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTVWXYZ";

pub fn bytes_to_crockford(buffer: &[u8]) -> String {
    let mut value: u32 = 0;
    let mut bit_count: u32 = 0;
    let mut out = String::new();
    for element in buffer {
        value = (value << 8) | *element as u32;
        bit_count += 8;
        while bit_count >= 5 {
            out.push(CROCKFORD_CHARACTERS[((value >> (bit_count - 5)) & 31) as usize] as char);
            bit_count -= 5;
        }
    }
    if bit_count > 0 {
        out.push(CROCKFORD_CHARACTERS[((value << (5 - bit_count)) & 31) as usize] as char);
    }
    out
}

fn attr<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    node.attrs
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

pub fn get_error_code_from_stream_error(node: &Node) -> (String, f64) {
    let first = match &node.content {
        Content::Children(items) => items.first(),
        _ => None,
    };
    let mut reason = first
        .map(|child| child.tag.clone())
        .unwrap_or_else(|| "unknown".to_string());
    let code = match attr(node, "code") {
        Some(code) if !code.is_empty() => js_to_number_str(code),
        _ => match reason.as_str() {
            "conflict" => 440.0,
            _ => 500.0,
        },
    };
    if code == 515.0 {
        reason = "restart required".to_string();
    }
    (reason, code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn key_author_follows_js_precedence() {
        let key = json!({ "fromMe": false, "participantAlt": "", "remoteJidAlt": "alt@s.whatsapp.net", "remoteJid": "x@s.whatsapp.net" });
        assert_eq!(get_key_author(&key, "me"), "alt@s.whatsapp.net");
        assert_eq!(
            get_key_author(&json!({ "fromMe": true, "remoteJid": "x" }), "me"),
            "me"
        );
        assert_eq!(get_key_author(&json!({}), "me"), "");
    }

    #[test]
    fn pads_and_endian() {
        assert_eq!(unpad_random_max16(&[1, 2, 3, 3, 3]).unwrap(), vec![1, 2]);
        assert!(unpad_random_max16(&[]).is_err());
        assert!(unpad_random_max16(&[1, 9]).is_err());
        assert_eq!(encode_big_endian(0x0102_0304 as f64, 4), vec![1, 2, 3, 4]);
        assert_eq!(encode_big_endian(1.0, 2), vec![0, 1]);
    }

    #[test]
    fn js_numeric_conversions() {
        assert_eq!(unix_timestamp_seconds(1_700_000_000_500.0), 1_700_000_000);
        assert_eq!(to_int32(-1.5), -1);
        assert_eq!(to_uint32(-1.0), 4294967295);
        assert!(js_to_number_str(" 503 ").eq(&503.0));
        assert!(js_to_number_str("503 Service").is_nan());
        assert_eq!(js_to_number_str(""), 0.0);
    }

    #[test]
    fn status_and_call_helpers() {
        assert_eq!(get_status_from_receipt_type(None), Some(3));
        assert_eq!(get_status_from_receipt_type(Some("played")), Some(5));
        assert_eq!(get_status_from_receipt_type(Some("read-self")), Some(4));
        assert_eq!(get_status_from_receipt_type(Some("nope")), None);
        assert_eq!(
            get_call_status_from_node("terminate", Some("timeout")),
            "timeout"
        );
        assert_eq!(get_call_status_from_node("terminate", None), "terminate");
        assert_eq!(get_call_status_from_node("other", None), "ringing");
    }

    #[test]
    fn ws_error_codes() {
        assert_eq!(
            get_code_from_ws_error(Some("Unexpected server response: 503"), None),
            503
        );
        assert_eq!(
            get_code_from_ws_error(Some("Unexpected server response: 200"), None),
            500
        );
        assert_eq!(
            get_code_from_ws_error(Some("boom"), Some("ECONNRESET")),
            408
        );
        assert_eq!(get_code_from_ws_error(Some("request timed out"), None), 408);
        assert_eq!(get_code_from_ws_error(Some("boom"), None), 500);
    }

    #[test]
    fn crockford_matches_reference() {
        assert_eq!(bytes_to_crockford(&[]), "");
        assert_eq!(bytes_to_crockford(&[0]), "11");
        assert_eq!(bytes_to_crockford(&[255]), "ZW");
        assert_eq!(bytes_to_crockford(&[1, 2, 3, 4, 5]), "15217216");
        assert!(is_wa_business_platform("smba"));
        assert!(!is_wa_business_platform("smb"));
    }

    #[test]
    fn stream_error_reason() {
        let node = Node {
            tag: "stream:error".to_string(),
            attrs: vec![],
            content: Content::Children(vec![Node {
                tag: "conflict".to_string(),
                attrs: vec![],
                content: Content::None,
            }]),
        };
        assert_eq!(
            get_error_code_from_stream_error(&node),
            ("conflict".to_string(), 440.0)
        );
        let node = Node {
            tag: "stream:error".to_string(),
            attrs: vec![("code".to_string(), "515".to_string())],
            content: Content::None,
        };
        assert_eq!(
            get_error_code_from_stream_error(&node),
            ("restart required".to_string(), 515.0)
        );
    }
}
