//! Port of `encodeBinaryNodeInner` dari `src/WABinary/encode.js`.

use crate::tokens::*;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub enum Content {
    None,
    Text(String),
    Bytes(Vec<u8>),
    Children(Vec<EncodeNode>),
}

#[derive(Clone, Debug)]
pub struct EncodeNode {
    pub tag: String,
    pub attrs: Vec<(String, Option<String>)>,
    pub content: Content,
}

fn token_map() -> &'static HashMap<&'static str, (Option<u8>, u8)> {
    static MAP: OnceLock<HashMap<&'static str, (Option<u8>, u8)>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for (i, token) in SINGLE_BYTE_TOKENS.iter().enumerate() {
            map.insert(*token, (None, i as u8));
        }
        for (dict, table) in DOUBLE_BYTE_TOKENS.iter().enumerate() {
            for (j, token) in table.iter().enumerate() {
                map.insert(*token, (Some(dict as u8), j as u8));
            }
        }
        map
    })
}

fn is_nibble(text: &str) -> bool {
    if text.is_empty() || text.len() > TAG_PACKED_MAX as usize {
        return false;
    }
    text.chars()
        .all(|c| c.is_ascii_digit() || c == '-' || c == '.')
}

fn is_hex(text: &str) -> bool {
    if text.is_empty() || text.len() > TAG_PACKED_MAX as usize {
        return false;
    }
    text.chars()
        .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c))
}

fn pack_nibble(c: char) -> Result<u8, String> {
    match c {
        '-' => Ok(10),
        '.' => Ok(11),
        '\0' => Ok(15),
        '0'..='9' => Ok(c as u8 - b'0'),
        _ => Err(format!("invalid byte for nibble \"{c}\"")),
    }
}

fn pack_hex(c: char) -> Result<u8, String> {
    match c {
        '0'..='9' => Ok(c as u8 - b'0'),
        'A'..='F' => Ok(10 + (c as u8 - b'A')),
        'a'..='f' => Ok(10 + (c as u8 - b'a')),
        '\0' => Ok(15),
        _ => Err(format!("Invalid hex char \"{c}\"")),
    }
}

fn write_byte_length(out: &mut Vec<u8>, length: usize) -> Result<(), String> {
    if length >= 4294967296 {
        return Err(format!("string too large to encode: {length}"));
    }
    if length >= 1 << 20 {
        out.push(TAG_BINARY_32);
        push_int(out, length as u32, 4);
    } else if length >= 256 {
        out.push(TAG_BINARY_20);
        push_int20(out, length as u32);
    } else {
        out.push(TAG_BINARY_8);
        out.push(length as u8);
    }
    Ok(())
}

fn push_int(out: &mut Vec<u8>, value: u32, n: usize) {
    for i in 0..n {
        let shift = (n - 1 - i) * 8;
        out.push(((value >> shift) & 0xff) as u8);
    }
}

fn push_int20(out: &mut Vec<u8>, value: u32) {
    out.push(((value >> 16) & 0x0f) as u8);
    out.push(((value >> 8) & 0xff) as u8);
    out.push((value & 0xff) as u8);
}

fn write_string_raw(out: &mut Vec<u8>, text: &str) -> Result<(), String> {
    let bytes = text.as_bytes();
    write_byte_length(out, bytes.len())?;
    out.extend_from_slice(bytes);
    Ok(())
}

fn write_packed_bytes(out: &mut Vec<u8>, text: &str, hex: bool) -> Result<(), String> {
    if text.len() > TAG_PACKED_MAX as usize {
        return Err("Too many bytes to pack".to_string());
    }
    out.push(if hex { TAG_HEX_8 } else { TAG_NIBBLE_8 });
    let mut rounded = text.len().div_ceil(2);
    if text.len() % 2 != 0 {
        rounded |= 128;
    }
    out.push(rounded as u8);
    let pack = |c: char| if hex { pack_hex(c) } else { pack_nibble(c) };
    let chars: Vec<char> = text.chars().collect();
    let half = chars.len() / 2;
    for i in 0..half {
        let a = pack(chars[2 * i])?;
        let b = pack(chars[2 * i + 1])?;
        out.push((a << 4) | b);
    }
    if chars.len() % 2 != 0 {
        let a = pack(chars[chars.len() - 1])?;
        let b = pack('\0')?;
        out.push((a << 4) | b);
    }
    Ok(())
}

struct JidDecoded {
    user: String,
    server: String,
    domain_type: f64,
    device: Option<f64>,
}

fn parse_int_js(text: &str) -> f64 {
    let trimmed = text.trim_start();
    let mut chars = trimmed.chars().peekable();
    let sign = match chars.peek() {
        Some('+') => {
            chars.next();
            1.0
        }
        Some('-') => {
            chars.next();
            -1.0
        }
        _ => 1.0,
    };
    let rest: String = chars.collect();
    if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        let digits: String = hex.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        if !digits.is_empty() {
            return sign * u64::from_str_radix(&digits, 16).unwrap_or(0) as f64;
        }
        return 0.0;
    }
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        f64::NAN
    } else {
        sign * digits.parse::<f64>().unwrap_or(f64::NAN)
    }
}

fn plus_js(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    if let Ok(value) = trimmed.parse::<f64>() {
        return value;
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if let Ok(value) = u64::from_str_radix(hex, 16) {
            return value as f64;
        }
    }
    f64::NAN
}

fn decode_jid(jid: &str) -> Option<JidDecoded> {
    let sep = jid.find('@')?;
    let server = &jid[sep + 1..];
    let combined = &jid[..sep];
    let mut colon = combined.split(':');
    let user_agent = colon.next().unwrap_or("");
    let device_raw = colon.next();
    let mut under = user_agent.split('_');
    let user = under.next().unwrap_or("");
    let agent = under.next();
    let domain_type = if server == "lid" {
        1.0
    } else if server == "hosted" {
        128.0
    } else if server == "hosted.lid" {
        129.0
    } else if let Some(agent) = agent {
        parse_int_js(agent)
    } else {
        0.0
    };
    let device = device_raw.filter(|d| !d.is_empty()).map(plus_js);
    Some(JidDecoded {
        user: user.to_string(),
        server: server.to_string(),
        domain_type,
        device,
    })
}

fn write_jid(out: &mut Vec<u8>, jid: &JidDecoded) -> Result<(), String> {
    if let Some(device) = jid.device {
        out.push(TAG_AD_JID);
        out.push(byte_of(jid.domain_type));
        out.push(byte_of(device));
        write_string(out, &jid.user)?;
    } else {
        out.push(TAG_JID_PAIR);
        if jid.user.is_empty() {
            out.push(TAG_LIST_EMPTY);
        } else {
            write_string(out, &jid.user)?;
        }
        write_string(out, &jid.server)?;
    }
    Ok(())
}

fn byte_of(value: f64) -> u8 {
    if value.is_nan() {
        0
    } else {
        (value as i64 & 0xff) as u8
    }
}

fn write_string(out: &mut Vec<u8>, text: &str) -> Result<(), String> {
    if text.is_empty() {
        return write_string_raw(out, text);
    }
    if let Some((dict, index)) = token_map().get(text) {
        if let Some(dict) = dict {
            out.push(TAG_DICTIONARY_0 + dict);
        }
        out.push(*index);
        return Ok(());
    }
    if is_nibble(text) {
        return write_packed_bytes(out, text, false);
    }
    if is_hex(text) {
        return write_packed_bytes(out, text, true);
    }
    match decode_jid(text) {
        Some(jid) => write_jid(out, &jid),
        None => write_string_raw(out, text),
    }
}

fn write_list_start(out: &mut Vec<u8>, list_size: usize) {
    if list_size == 0 {
        out.push(TAG_LIST_EMPTY);
    } else if list_size < 256 {
        out.push(TAG_LIST_8);
        out.push(list_size as u8);
    } else {
        out.push(TAG_LIST_16);
        push_int(out, list_size as u32, 2);
    }
}

fn write_node(node: &EncodeNode, out: &mut Vec<u8>) -> Result<(), String> {
    if node.tag.is_empty() {
        return Err("Invalid node: tag cannot be undefined".to_string());
    }
    let has_content = !matches!(node.content, Content::None);
    write_list_start(out, 2 * node.attrs.len() + 1 + usize::from(has_content));
    write_string(out, &node.tag)?;
    for (key, value) in &node.attrs {
        if let Some(value) = value {
            write_string(out, key)?;
            write_string(out, value)?;
        }
    }
    match &node.content {
        Content::None => {}
        Content::Text(text) => write_string(out, text)?,
        Content::Bytes(bytes) => {
            write_byte_length(out, bytes.len())?;
            out.extend_from_slice(bytes);
        }
        Content::Children(items) => {
            write_list_start(out, items.len());
            for item in items {
                write_node(item, out)?;
            }
        }
    }
    Ok(())
}

pub fn encode_binary_node(node: &EncodeNode) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8];
    write_node(node, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn attr(key: &str, value: Option<&str>) -> (String, Option<String>) {
        (key.to_string(), value.map(str::to_string))
    }

    #[test]
    fn encodes_message_node_with_enc_child() {
        let node = EncodeNode {
            tag: "message".to_string(),
            attrs: vec![
                attr("to", Some("628111@s.whatsapp.net")),
                attr("id", Some("3EB0X")),
                attr("type", Some("text")),
            ],
            content: Content::Children(vec![EncodeNode {
                tag: "enc".to_string(),
                attrs: vec![attr("v", Some("2")), attr("type", Some("msg"))],
                content: Content::Bytes(vec![1, 2, 3]),
            }]),
        };
        assert_eq!(
            hex(&encode_binary_node(&node).unwrap()),
            "00f8081311faff036281110308fc0533454230580438f801f8061d5145044dfc03010203"
        );
    }

    #[test]
    fn encodes_small_nodes_like_the_js_encoder() {
        let receipt = EncodeNode {
            tag: "receipt".to_string(),
            attrs: vec![attr("id", Some("1"))],
            content: Content::None,
        };
        assert_eq!(hex(&encode_binary_node(&receipt).unwrap()), "00f803070855");

        let empty_value = EncodeNode {
            tag: "x".to_string(),
            attrs: vec![attr("a", Some(""))],
            content: Content::None,
        };
        assert_eq!(
            hex(&encode_binary_node(&empty_value).unwrap()),
            "00f803fc0178fc0161fc00"
        );
    }

    #[test]
    fn packs_hex_and_ad_jid() {
        let packed = EncodeNode {
            tag: "x".to_string(),
            attrs: vec![attr("a", Some("DEADBEEF"))],
            content: Content::None,
        };
        assert_eq!(
            hex(&encode_binary_node(&packed).unwrap()),
            "00f803fc0178fc0161fb04deadbeef"
        );

        let jid = EncodeNode {
            tag: "x".to_string(),
            attrs: vec![attr("a", Some("628111:5@s.whatsapp.net"))],
            content: Content::None,
        };
        assert_eq!(
            hex(&encode_binary_node(&jid).unwrap()),
            "00f803fc0178fc0161f70005ff03628111"
        );
    }

    #[test]
    fn non_string_attribute_counts_in_list_size_but_writes_nothing() {
        let node = EncodeNode {
            tag: "x".to_string(),
            attrs: vec![attr("a", Some("x")), attr("t", None)],
            content: Content::None,
        };
        assert_eq!(
            hex(&encode_binary_node(&node).unwrap()),
            "00f805fc0178fc0161fc0178"
        );
    }

    #[test]
    fn rejects_empty_tag() {
        let node = EncodeNode {
            tag: String::new(),
            attrs: vec![],
            content: Content::None,
        };
        assert_eq!(
            encode_binary_node(&node).err().as_deref(),
            Some("Invalid node: tag cannot be undefined")
        );
    }
}
