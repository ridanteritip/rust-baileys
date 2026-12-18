//! Port of `decodeDecompressedBinaryNode` dari `src/WABinary/decode.js`.

use crate::tokens::*;

pub enum Content {
    None,
    Text(String),
    Bytes(Vec<u8>),
    Children(Vec<Node>),
}

pub struct Node {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub content: Content,
}

pub struct Reader<'a> {
    buf: &'a [u8],
    index: usize,
}

fn unpack_nibble(value: u8) -> Result<char, String> {
    match value {
        0..=9 => Ok((b'0' + value) as char),
        10 => Ok('-'),
        11 => Ok('.'),
        15 => Ok('\0'),
        _ => Err(format!("invalid nibble: {value}")),
    }
}

fn unpack_hex(value: u8) -> Result<char, String> {
    match value {
        0..=9 => Ok((b'0' + value) as char),
        10..=15 => Ok((b'A' + value - 10) as char),
        _ => Err(format!("invalid hex: {value}")),
    }
}

fn unpack_byte(tag: u8, value: u8) -> Result<char, String> {
    if tag == TAG_NIBBLE_8 {
        unpack_nibble(value)
    } else if tag == TAG_HEX_8 {
        unpack_hex(value)
    } else {
        Err(format!("unknown tag: {tag}"))
    }
}

fn get_token_double(index1: u8, index2: u8) -> Result<String, String> {
    let Some(dict) = DOUBLE_BYTE_TOKENS.get(index1 as usize) else {
        return Err(format!("Invalid double token dict ({index1})"));
    };
    match dict.get(index2 as usize) {
        Some(value) => Ok((*value).to_string()),
        None => Err(format!("Invalid double token ({index2})")),
    }
}

impl Reader<'_> {
    fn check_eos(&self, length: usize) -> Result<(), String> {
        if self.index + length > self.buf.len() {
            Err("end of stream".to_string())
        } else {
            Ok(())
        }
    }

    fn next(&mut self) -> u8 {
        let value = self.buf[self.index];
        self.index += 1;
        value
    }

    fn read_byte(&mut self) -> Result<u8, String> {
        self.check_eos(1)?;
        Ok(self.next())
    }

    fn read_slice(&mut self, n: usize) -> Result<&[u8], String> {
        self.check_eos(n)?;
        let value = &self.buf[self.index..self.index + n];
        self.index += n;
        Ok(value)
    }

    fn read_utf8(&mut self, n: usize) -> Result<String, String> {
        let bytes = self.read_slice(n)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn read_int(&mut self, n: usize) -> Result<u32, String> {
        self.check_eos(n)?;
        let mut val: u32 = 0;
        for i in 0..n {
            let shift = (n - 1 - i) * 8;
            val |= (self.next() as u32) << shift;
        }
        Ok(val)
    }

    fn read_int20(&mut self) -> Result<u32, String> {
        self.check_eos(3)?;
        Ok(((self.next() as u32 & 15) << 16) + ((self.next() as u32) << 8) + self.next() as u32)
    }

    fn read_packed8(&mut self, tag: u8) -> Result<String, String> {
        let start_byte = self.read_byte()?;
        let mut value = String::new();
        for _ in 0..(start_byte & 127) {
            let cur_byte = self.read_byte()?;
            value.push(unpack_byte(tag, (cur_byte & 0xf0) >> 4)?);
            value.push(unpack_byte(tag, cur_byte & 0x0f)?);
        }
        if start_byte >> 7 != 0 {
            value.pop();
        }
        Ok(value)
    }

    fn read_list_size(&mut self, tag: u8) -> Result<usize, String> {
        match tag {
            TAG_LIST_EMPTY => Ok(0),
            TAG_LIST_8 => Ok(self.read_byte()? as usize),
            TAG_LIST_16 => Ok(self.read_int(2)? as usize),
            _ => Err(format!("invalid tag for list size: {tag}")),
        }
    }
}

fn jid_with_device(user: &str, server: &str, device: u8) -> String {
    if device != 0 {
        format!("{user}:{device}@{server}")
    } else {
        format!("{user}@{server}")
    }
}

fn read_jid_pair(r: &mut Reader) -> Result<String, String> {
    let i = {
        let tag = r.read_byte()?;
        read_string(r, tag)?
    };
    let j = {
        let tag = r.read_byte()?;
        read_string(r, tag)?
    };
    if !j.is_empty() {
        Ok(format!("{i}@{j}"))
    } else {
        Err(format!("invalid jid pair: {i}, {j}"))
    }
}

fn read_ad_jid(r: &mut Reader) -> Result<String, String> {
    let domain_type = r.read_byte()?;
    let device = r.read_byte()?;
    let user = {
        let tag = r.read_byte()?;
        read_string(r, tag)?
    };
    let server = match domain_type {
        1 => "lid",
        128 => "hosted",
        129 => "hosted.lid",
        _ => "s.whatsapp.net",
    };
    Ok(jid_with_device(&user, server, device))
}

fn read_fb_jid(r: &mut Reader) -> Result<String, String> {
    let user = {
        let tag = r.read_byte()?;
        read_string(r, tag)?
    };
    let device = r.read_int(2)?;
    let server = {
        let tag = r.read_byte()?;
        read_string(r, tag)?
    };
    Ok(format!("{user}:{device}@{server}"))
}

fn read_interop_jid(r: &mut Reader) -> Result<String, String> {
    let user = {
        let tag = r.read_byte()?;
        read_string(r, tag)?
    };
    let device = r.read_int(2)?;
    let integrator = r.read_int(2)?;
    let before = r.index;
    let server = match r.read_byte().and_then(|tag| read_string(r, tag)) {
        Ok(value) => value,
        Err(_) => {
            r.index = before;
            "interop".to_string()
        }
    };
    Ok(format!("{integrator}-{user}:{device}@{server}"))
}

fn read_string(r: &mut Reader, tag: u8) -> Result<String, String> {
    if tag >= 1 && (tag as usize) < SINGLE_BYTE_TOKENS.len() {
        return Ok(SINGLE_BYTE_TOKENS[tag as usize].to_string());
    }
    match tag {
        TAG_DICTIONARY_0 | TAG_DICTIONARY_1 | TAG_DICTIONARY_2 | TAG_DICTIONARY_3 => {
            let index2 = r.read_byte()?;
            get_token_double(tag - TAG_DICTIONARY_0, index2)
        }
        TAG_LIST_EMPTY => Ok(String::new()),
        TAG_BINARY_8 => {
            let length = r.read_byte()? as usize;
            r.read_utf8(length)
        }
        TAG_BINARY_20 => {
            let length = r.read_int20()? as usize;
            r.read_utf8(length)
        }
        TAG_BINARY_32 => {
            let length = r.read_int(4)? as usize;
            r.read_utf8(length)
        }
        TAG_JID_PAIR => read_jid_pair(r),
        TAG_FB_JID => read_fb_jid(r),
        TAG_INTEROP_JID => read_interop_jid(r),
        TAG_AD_JID => read_ad_jid(r),
        TAG_HEX_8 | TAG_NIBBLE_8 => r.read_packed8(tag),
        _ => Err(format!("invalid string with tag: {tag}")),
    }
}

fn read_list(r: &mut Reader, tag: u8) -> Result<Vec<Node>, String> {
    let size = r.read_list_size(tag)?;
    let mut items = Vec::with_capacity(size.min(64));
    for _ in 0..size {
        items.push(decode_node(r)?);
    }
    Ok(items)
}

pub fn decode_node(r: &mut Reader) -> Result<Node, String> {
    let list_size = {
        let tag = r.read_byte()?;
        r.read_list_size(tag)?
    };
    let header = {
        let tag = r.read_byte()?;
        read_string(r, tag)?
    };
    if list_size == 0 || header.is_empty() {
        return Err("invalid node".to_string());
    }
    let attributes_length = (list_size - 1) >> 1;
    let mut attrs: Vec<(String, String)> = Vec::with_capacity(attributes_length.min(16));
    for _ in 0..attributes_length {
        let key = {
            let tag = r.read_byte()?;
            read_string(r, tag)?
        };
        let value = {
            let tag = r.read_byte()?;
            read_string(r, tag)?
        };
        match attrs.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, slot)) => *slot = value,
            None => attrs.push((key, value)),
        }
    }
    let mut content = Content::None;
    if list_size % 2 == 0 {
        let tag = r.read_byte()?;
        if tag == TAG_LIST_EMPTY || tag == TAG_LIST_8 || tag == TAG_LIST_16 {
            content = Content::Children(read_list(r, tag)?);
        } else {
            content = match tag {
                TAG_BINARY_8 => {
                    let length = r.read_byte()? as usize;
                    Content::Bytes(r.read_slice(length)?.to_vec())
                }
                TAG_BINARY_20 => {
                    let length = r.read_int20()? as usize;
                    Content::Bytes(r.read_slice(length)?.to_vec())
                }
                TAG_BINARY_32 => {
                    let length = r.read_int(4)? as usize;
                    Content::Bytes(r.read_slice(length)?.to_vec())
                }
                _ => Content::Text(read_string(r, tag)?),
            };
        }
    }
    Ok(Node {
        tag: header,
        attrs,
        content,
    })
}

pub fn decode_decompressed(buffer: &[u8]) -> Result<Node, String> {
    let mut reader = Reader {
        buf: buffer,
        index: 0,
    };
    decode_node(&mut reader)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
            .collect()
    }

    fn attrs(node: &Node) -> Vec<(&str, &str)> {
        node.attrs
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect()
    }

    #[test]
    fn decodes_message_with_enc_child() {
        let bytes =
            from_hex("f8081311faff036281110308fc0533454230580438f801f8061d5145044dfc03010203");
        let node = decode_decompressed(&bytes).expect("decode");
        assert_eq!(node.tag, "message");
        assert_eq!(
            attrs(&node),
            vec![
                ("to", "628111@s.whatsapp.net"),
                ("id", "3EB0X"),
                ("type", "text")
            ]
        );
        let Content::Children(children) = &node.content else {
            panic!("expected children");
        };
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].tag, "enc");
        let Content::Bytes(data) = &children[0].content else {
            panic!("expected bytes");
        };
        assert_eq!(data, &vec![1, 2, 3]);
    }

    #[test]
    fn rejects_short_and_invalid_input() {
        assert_eq!(
            decode_decompressed(&[]).err().as_deref(),
            Some("end of stream")
        );
        assert_eq!(
            decode_decompressed(&[0xfc]).err().as_deref(),
            Some("invalid tag for list size: 252")
        );
    }
}
