//! Pure-Rust core helpers for rust-baileys — partial rewrite of elaina-baileys.
//! Fork credit: elaina-baileys by RexxHayanasi — https://github.com/rexxzyid/elaina-baileys — @rexxhayanasidev/elaina-baileys
//!
//! Tahap awal: port `src/WABinary/jid-utils.js` (jid decode/encode/normalize).
//! Modul ini sengaja tanpa dependensi supaya bisa diuji hanya dengan `cargo test`.

pub mod audio_duration;
pub mod encode;
pub mod internal_generics;
pub mod jid_helpers;
pub mod native_flow;
pub mod newsletter_status;
pub mod node_utils;
pub mod sniff;
pub mod tokens;
pub mod voice;
pub mod wabinary;
pub mod wam;
pub mod wam_constants;

pub const S_WHATSAPP_NET: &str = "@s.whatsapp.net";

pub const DOMAIN_WHATSAPP: u32 = 0;
pub const DOMAIN_LID: u32 = 1;
pub const DOMAIN_HOSTED: u32 = 128;
pub const DOMAIN_HOSTED_LID: u32 = 129;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JidDecoded {
    pub server: String,
    pub user: String,
    pub domain_type: u32,
    pub device: Option<u32>,
}

pub fn jid_decode(jid: &str) -> Option<JidDecoded> {
    let sep = jid.find('@')?;
    let server = &jid[sep + 1..];
    let user_combined = &jid[..sep];

    let (user_agent, device_raw) = match user_combined.split_once(':') {
        Some((ua, dev)) => (ua, Some(dev)),
        None => (user_combined, None),
    };
    let (user, agent_raw) = match user_agent.split_once('_') {
        Some((u, a)) => (u, Some(a)),
        None => (user_agent, None),
    };

    let mut domain_type = DOMAIN_WHATSAPP;
    let mut agent: Option<&str> = agent_raw;
    if server == "lid" {
        domain_type = DOMAIN_LID;
        agent = None;
    } else if server == "hosted" {
        domain_type = DOMAIN_HOSTED;
        agent = None;
    } else if server == "hosted.lid" {
        domain_type = DOMAIN_HOSTED_LID;
        agent = None;
    } else if let Some(a) = agent {
        match a.parse::<u32>() {
            Ok(v) => domain_type = v,
            Err(_) => agent = None,
        }
    }
    let _ = agent;

    let device = device_raw.and_then(|d| {
        if d.is_empty() {
            None
        } else {
            d.parse::<u32>().ok()
        }
    });

    Some(JidDecoded {
        server: server.to_string(),
        user: user.to_string(),
        domain_type,
        device,
    })
}

pub fn jid_encode(user: &str, server: &str, device: Option<u32>, agent: Option<u32>) -> String {
    let mut out = String::with_capacity(user.len() + server.len() + 16);
    out.push_str(user);
    if let Some(a) = agent {
        out.push('_');
        out.push_str(&a.to_string());
    }
    if let Some(d) = device {
        out.push(':');
        out.push_str(&d.to_string());
    }
    out.push('@');
    out.push_str(if server.is_empty() { "lid" } else { server });
    out
}

pub fn jid_normalized_user(jid: &str) -> String {
    match jid_decode(jid) {
        Some(d) => {
            let server = if d.server == "c.us" {
                &S_WHATSAPP_NET[1..]
            } else {
                d.server.as_str()
            };
            jid_encode(&d.user, server, None, None)
        }
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_device_and_domain() {
        let d = jid_decode("628111:5@s.whatsapp.net").unwrap();
        assert_eq!(d.user, "628111");
        assert_eq!(d.server, "s.whatsapp.net");
        assert_eq!(d.device, Some(5));
        assert_eq!(d.domain_type, DOMAIN_WHATSAPP);
    }

    #[test]
    fn decode_agent_sets_domain_type() {
        let d = jid_decode("628111_3:2@c.us").unwrap();
        assert_eq!(d.user, "628111");
        assert_eq!(d.domain_type, 3);
        assert_eq!(d.device, Some(2));
    }

    #[test]
    fn decode_lid_and_hosted() {
        assert_eq!(jid_decode("abc@lid").unwrap().domain_type, DOMAIN_LID);
        assert_eq!(jid_decode("abc@hosted").unwrap().domain_type, DOMAIN_HOSTED);
        assert_eq!(
            jid_decode("abc@hosted.lid").unwrap().domain_type,
            DOMAIN_HOSTED_LID
        );
        assert!(jid_decode("tanpa-at").is_none());
    }

    #[test]
    fn normalize_drops_device_and_maps_c_us() {
        assert_eq!(
            jid_normalized_user("628111:5@s.whatsapp.net"),
            "628111@s.whatsapp.net"
        );
        assert_eq!(jid_normalized_user("628111@c.us"), "628111@s.whatsapp.net");
        assert_eq!(jid_normalized_user("777@lid"), "777@lid");
        assert_eq!(jid_normalized_user("bukan-jid"), "");
        assert_eq!(jid_normalized_user("abc_1:2@g.us"), "abc@g.us");
    }

    #[test]
    fn encode_roundtrip() {
        assert_eq!(
            jid_encode("628111", "s.whatsapp.net", Some(2), None),
            "628111:2@s.whatsapp.net"
        );
        assert_eq!(
            jid_encode("628111", "s.whatsapp.net", None, Some(1)),
            "628111_1@s.whatsapp.net"
        );
        assert_eq!(jid_encode("", "", None, None), "@lid");
    }
}
