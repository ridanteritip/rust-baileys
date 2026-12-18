//! napi-rs bindings for rust-baileys — partial Rust rewrite of elaina-baileys.
//! Fork credit: elaina-baileys by RexxHayanasi — https://github.com/rexxzyid/elaina-baileys — @rexxhayanasidev/elaina-baileys
use napi_derive::napi;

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
