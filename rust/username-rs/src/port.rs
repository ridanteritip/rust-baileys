//! The Rust port of `src/username/`.
#![forbid(unsafe_code)]

use crate::js;
use serde_json::{Map, Value};

const USERNAME_MIN_LENGTH: usize = 3;
const USERNAME_MAX_LENGTH: usize = 35;

const RESERVED_SUFFIXES: [&str; 12] = [
    ".com", ".org", ".net", ".int", ".edu", ".gov", ".mil", ".arpa", ".html", ".htm", ".txt",
    ".xml",
];
const RESERVED_WORDS: [&str; 4] = ["whatsapp", "instagram", "facebook", "oculus"];

fn is_allowed_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

fn is_pin(value: &str) -> bool {
    value.chars().count() == 4 && value.chars().all(|c| c.is_ascii_digit())
}

fn js_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) => true,
        Value::Object(_) => !js::is_undefined(value),
    }
}

fn js_to_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => js::number_to_string(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() || js::is_undefined(item) {
                    String::new()
                } else {
                    js_to_string(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(map) => {
            if js::is_undefined(value) {
                "undefined".to_string()
            } else if let Some(text) = map.get("$num").and_then(Value::as_str) {
                text.to_string()
            } else {
                "[object Object]".to_string()
            }
        }
    }
}

fn strip_prefix(username: &Value) -> Value {
    match username {
        Value::String(s) => match s.strip_prefix('@') {
            Some(rest) => Value::String(rest.to_string()),
            None => username.clone(),
        },
        _ => username.clone(),
    }
}

fn read_string(value: Option<&Value>) -> Option<String> {
    let Value::String(s) = value? else {
        return None;
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn string_or_null(value: Option<String>) -> Value {
    match value {
        Some(text) => Value::String(text),
        None => Value::Null,
    }
}

fn normalized_jid(jid: &Value) -> Option<String> {
    let value = read_string(Some(jid))?;
    if value.contains('@') {
        Some(value)
    } else {
        Some(format!("{value}@lid"))
    }
}

fn validation_error(kind: &str) -> Value {
    serde_json::json!({ "isValid": false, "errorType": kind })
}

fn notification_base(operation: &str) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert(
        "operation".to_string(),
        Value::String(operation.to_string()),
    );
    map.insert("id".to_string(), Value::Null);
    map.insert("username".to_string(), Value::Null);
    map.insert("displayName".to_string(), Value::Null);
    map.insert("state".to_string(), Value::Null);
    map.insert("pin".to_string(), Value::Null);
    map.insert("context".to_string(), Value::Null);
    map.insert("hash".to_string(), Value::Null);
    map.insert("self".to_string(), Value::Bool(false));
    map.insert("hasInfo".to_string(), Value::Bool(false));
    map
}

/// Port of `stripUsernamePrefix` (`src/username/index.js:21`).
pub fn strip_username_prefix(username: Value) -> Result<Value, String> {
    Ok(strip_prefix(&username))
}

/// Port of `displayUsername` (`src/username/index.js:24`).
pub fn display_username(username: Value) -> Result<Value, String> {
    let value = strip_prefix(&username);
    Ok(Value::String(format!("@{}", js_to_string(&value))))
}

/// Port of `validateUsername` (`src/username/index.js:27`).
pub fn validate_username(username: Value) -> Result<Value, String> {
    let value = strip_prefix(&username);
    let Value::String(s) = &value else {
        return Ok(validation_error("INVALID_CHARACTER"));
    };
    if !s.chars().all(is_allowed_char) {
        return Ok(validation_error("INVALID_CHARACTER"));
    }
    let length = s.chars().count();
    if !(USERNAME_MIN_LENGTH..=USERNAME_MAX_LENGTH).contains(&length) {
        return Ok(validation_error("INVALID_LENGTH"));
    }
    if !s.chars().any(|c| c.is_ascii_alphabetic()) {
        return Ok(validation_error("INVALID_NO_LETTERS"));
    }
    if s.starts_with('.') || s.ends_with('.') || s.contains("..") {
        return Ok(validation_error("INVALID_PERIODS"));
    }
    let lowered = s.to_ascii_lowercase();
    if lowered.starts_with("www.") {
        return Ok(validation_error("INVALID_WWW_PREFIX"));
    }
    if RESERVED_SUFFIXES
        .iter()
        .any(|suffix| lowered.ends_with(suffix))
    {
        return Ok(validation_error("INVALID_DOMAIN_SUFFIX"));
    }
    if RESERVED_WORDS.iter().any(|word| lowered.contains(word)) {
        return Ok(validation_error("INVALID_WORD"));
    }
    Ok(serde_json::json!({ "isValid": true }))
}

/// Port of `isUsernamePin` (`src/username/index.js:57`).
pub fn is_username_pin(pin: Value) -> Result<Value, String> {
    let ok = matches!(&pin, Value::String(s) if is_pin(s));
    Ok(Value::Bool(ok))
}

/// Port of `normalizeUsernameJid` (`src/username/notification.js:6`).
pub fn normalize_username_jid(jid: Value) -> Result<Value, String> {
    Ok(string_or_null(normalized_jid(&jid)))
}

/// Port of `parseUsernameNotification` (`src/username/notification.js:27`).
pub fn parse_username_notification(operation: Value, data: Value) -> Result<Value, String> {
    let Some(op) = operation.as_str() else {
        return Ok(Value::Null);
    };
    let is_object = data.is_object() && !js::is_undefined(&data);
    if !is_object && !data.is_array() {
        return Ok(Value::Null);
    }
    match op {
        "UsernameSetNotification" => {
            let payload = data.get("xwa2_notify_username_on_change");
            let Some(id) = payload.and_then(|p| p.get("lid")).and_then(normalized_jid) else {
                return Ok(Value::Null);
            };
            let mut map = notification_base(op);
            map.insert("id".to_string(), Value::String(id));
            map.insert(
                "username".to_string(),
                string_or_null(read_string(payload.and_then(|p| p.get("username")))),
            );
            map.insert("hasInfo".to_string(), Value::Bool(true));
            Ok(Value::Object(map))
        }
        "UsernameDeleteNotification" => {
            let payload = data.get("xwa2_notify_username_delete");
            let Some(id) = payload.and_then(|p| p.get("lid")).and_then(normalized_jid) else {
                return Ok(Value::Null);
            };
            let mut map = notification_base(op);
            map.insert("id".to_string(), Value::String(id));
            map.insert(
                "displayName".to_string(),
                string_or_null(read_string(payload.and_then(|p| p.get("display_name")))),
            );
            map.insert("hasInfo".to_string(), Value::Bool(true));
            Ok(Value::Object(map))
        }
        "UsernameUpdateNotification" => {
            let payload = data.get("xwa2_notify_username_on_update_side_sub");
            let Some(hash) = read_string(payload.and_then(|p| p.get("hash"))) else {
                return Ok(Value::Null);
            };
            let mut map = notification_base(op);
            map.insert("hash".to_string(), Value::String(hash));
            Ok(Value::Object(map))
        }
        "AccountSyncUsernameNotification" => {
            let payload = data.get("xwa2_notify_wa_user");
            let Some(id) = payload
                .and_then(|p| p.get("lid_jid"))
                .and_then(normalized_jid)
            else {
                return Ok(Value::Null);
            };
            let info = payload
                .and_then(|p| p.get("username_info"))
                .filter(|v| !v.is_null() && !js::is_undefined(v));
            let pin = read_string(info.and_then(|i| i.get("pin"))).filter(|p| is_pin(p));
            let mut map = notification_base(op);
            map.insert("id".to_string(), Value::String(id));
            map.insert(
                "username".to_string(),
                string_or_null(read_string(info.and_then(|i| i.get("username")))),
            );
            map.insert(
                "state".to_string(),
                string_or_null(read_string(info.and_then(|i| i.get("state")))),
            );
            map.insert("pin".to_string(), string_or_null(pin));
            map.insert(
                "context".to_string(),
                string_or_null(read_string(info.and_then(|i| i.get("context")))),
            );
            map.insert("self".to_string(), Value::Bool(true));
            map.insert(
                "hasInfo".to_string(),
                Value::Bool(info.is_some_and(js_truthy)),
            );
            Ok(Value::Object(map))
        }
        _ => Ok(Value::Null),
    }
}
