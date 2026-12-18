//! napi-rs bindings for rust-baileys — partial Rust rewrite of elaina-baileys.
//! Fork credit: elaina-baileys by RexxHayanasi — https://github.com/rexxzyid/elaina-baileys — @rexxhayanasidev/elaina-baileys
use napi_derive::napi;

use baileys_core::wabinary::{Content, Node};
use indexmap::IndexMap;
use napi::bindgen_prelude::{Buffer, Either3};

#[napi(object)]
pub struct BinaryNodeJs {
    pub tag: String,
    pub attrs: IndexMap<String, String>,
    pub content: Option<Either3<String, Buffer, Vec<BinaryNodeJs>>>,
}

fn node_to_js(node: Node) -> BinaryNodeJs {
    let content = match node.content {
        Content::None => None,
        Content::Text(text) => Some(Either3::A(text)),
        Content::Bytes(bytes) => Some(Either3::B(Buffer::from(bytes))),
        Content::Children(children) => Some(Either3::C(children.into_iter().map(node_to_js).collect())),
    };
    BinaryNodeJs {
        tag: node.tag,
        attrs: node.attrs.into_iter().collect(),
        content,
    }
}

#[napi]
pub fn decode_binary_node(buf: Buffer) -> napi::Result<BinaryNodeJs> {
    let node = baileys_core::wabinary::decode_decompressed(&buf).map_err(napi::Error::from_reason)?;
    Ok(node_to_js(node))
}

#[napi]
pub fn jid_normalized_user(jid: String) -> String {
    baileys_core::jid_normalized_user(&jid)
}

#[napi(object)]
pub struct JidDecodedJs {
    pub server: String,
    pub user: String,
    pub domain_type: u32,
    pub device: Option<u32>,
}

#[napi]
pub fn jid_decode(jid: String) -> Option<JidDecodedJs> {
    baileys_core::jid_decode(&jid).map(|d| JidDecodedJs {
        server: d.server,
        user: d.user,
        domain_type: d.domain_type,
        device: d.device,
    })
}

#[napi]
pub fn jid_encode(user: String, server: String, device: Option<u32>, agent: Option<u32>) -> String {
    baileys_core::jid_encode(&user, &server, device, agent)
}

#[napi]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
