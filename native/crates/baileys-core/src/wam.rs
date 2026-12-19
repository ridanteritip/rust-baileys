//! Port of `src/WAM/encode.js` (encoder WhatsApp Web analytics).

use crate::wam_constants::{
    FLAG_BYTE, FLAG_EVENT, FLAG_EXTENDED, FLAG_FIELD, FLAG_GLOBAL, WAM_EVENTS, WAM_GLOBALS,
};

#[derive(Clone, Debug, PartialEq)]
pub enum WamValue {
    Null,
    Bool(bool),
    Num(f64),
    Text(String),
}

pub struct WamEvent {
    pub name: String,
    pub props: Vec<(String, WamValue)>,
    pub globals: Vec<(String, WamValue)>,
}

pub struct WamBinaryInfo {
    pub protocol_version: u8,
    pub sequence: u16,
    pub events: Vec<WamEvent>,
}

fn serialize_header(out: &mut Vec<u8>, key: u32, flag: u8) {
    if key < 256 {
        out.push(flag);
        out.push(key as u8);
    } else {
        out.push(flag | FLAG_BYTE);
        out.extend_from_slice(&(key as u16).to_le_bytes());
    }
}

fn serialize_data(key: u32, value: &WamValue, flag: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    match value {
        WamValue::Null => {
            if flag == FLAG_GLOBAL {
                serialize_header(&mut out, key, flag);
                return Ok(out);
            }
        }
        WamValue::Bool(value) => {
            let encoded = if *value { 1u32 } else { 0 };
            serialize_header(&mut out, key, flag | ((encoded + 1) << 4) as u8);
            return Ok(out);
        }
        WamValue::Num(number) => {
            let number = *number;
            if number.is_finite() && number.fract() == 0.0 {
                if number == 0.0 || number == 1.0 {
                    serialize_header(&mut out, key, flag | (((number as u32) + 1) << 4) as u8);
                } else if (-128.0..128.0).contains(&number) {
                    serialize_header(&mut out, key, flag | (3 << 4));
                    out.push(number as i8 as u8);
                } else if (-32768.0..32768.0).contains(&number) {
                    serialize_header(&mut out, key, flag | (4 << 4));
                    out.extend_from_slice(&(number as i16).to_le_bytes());
                } else if (-2147483648.0..2147483648.0).contains(&number) {
                    serialize_header(&mut out, key, flag | (5 << 4));
                    out.extend_from_slice(&(number as i32).to_le_bytes());
                } else {
                    serialize_header(&mut out, key, flag | (7 << 4));
                    out.extend_from_slice(&number.to_le_bytes());
                }
            } else {
                serialize_header(&mut out, key, flag | (7 << 4));
                out.extend_from_slice(&number.to_le_bytes());
            }
            return Ok(out);
        }
        WamValue::Text(text) => {
            let bytes = text.as_bytes();
            if bytes.len() < 256 {
                serialize_header(&mut out, key, flag | (8 << 4));
                out.push(bytes.len() as u8);
            } else if bytes.len() < 65536 {
                serialize_header(&mut out, key, flag | (9 << 4));
                out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            } else {
                serialize_header(&mut out, key, flag | (10 << 4));
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            }
            out.extend_from_slice(bytes);
            return Ok(out);
        }
    }
    Err("missing".to_string())
}

pub fn encode_wam(info: &WamBinaryInfo) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    out.extend_from_slice(b"WAM");
    out.push(info.protocol_version);
    out.push(1);
    out.extend_from_slice(&info.sequence.to_be_bytes());
    out.push(0);
    for event in &info.events {
        for (key, value) in &event.globals {
            let id = WAM_GLOBALS
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, id)| *id)
                .ok_or_else(|| format!("unknown global: {key}"))?;
            out.extend_from_slice(&serialize_data(id, value, FLAG_GLOBAL)?);
        }
        let def = WAM_EVENTS
            .iter()
            .find(|def| def.name == event.name)
            .ok_or_else(|| format!("unknown event: {}", event.name))?;
        let mut extended = false;
        for (_, value) in &event.props {
            if !matches!(value, WamValue::Null) {
                extended = true;
            }
        }
        let event_flag = if extended {
            FLAG_EVENT
        } else {
            FLAG_EVENT | FLAG_EXTENDED
        };
        let negative_weight = WamValue::Num(-(def.weight as f64));
        out.extend_from_slice(&serialize_data(def.id, &negative_weight, event_flag)?);
        for (i, (key, value)) in event.props.iter().enumerate() {
            let id = def
                .props
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, id)| *id)
                .ok_or_else(|| format!("unknown prop: {key}"))?;
            let has_more = i < event.props.len() - 1;
            let field_flag = if has_more {
                FLAG_EVENT
            } else {
                FLAG_FIELD | FLAG_EXTENDED
            };
            out.extend_from_slice(&serialize_data(id, value, field_flag)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_header_and_small_event() {
        let info = WamBinaryInfo {
            protocol_version: 5,
            sequence: 7,
            events: vec![WamEvent {
                name: "WamDroppedEvent".to_string(),
                props: vec![
                    ("droppedEventCode".to_string(), WamValue::Num(3.0)),
                    ("droppedEventCount".to_string(), WamValue::Num(42.0)),
                    ("isFromWamsys".to_string(), WamValue::Bool(true)),
                ],
                globals: vec![],
            }],
        };
        let out = encode_wam(&info).expect("encode");
        assert_eq!(&out[..4], b"WAM\x05");
        assert_eq!(&out[4..8], &[1, 0, 7, 0]);
    }

    #[test]
    fn rejects_unknown_event_and_null_event_value() {
        let unknown = WamBinaryInfo {
            protocol_version: 5,
            sequence: 1,
            events: vec![WamEvent {
                name: "Nope".to_string(),
                props: vec![],
                globals: vec![],
            }],
        };
        assert!(encode_wam(&unknown).is_err());

        let null_prop = WamBinaryInfo {
            protocol_version: 5,
            sequence: 1,
            events: vec![WamEvent {
                name: "WamDroppedEvent".to_string(),
                props: vec![("droppedEventCode".to_string(), WamValue::Null)],
                globals: vec![],
            }],
        };
        assert_eq!(encode_wam(&null_prop).err().as_deref(), Some("missing"));
    }
}
