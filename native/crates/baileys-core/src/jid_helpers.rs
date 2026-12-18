//! Sisa helper `src/WABinary/jid-utils.js` (di luar decode/encode/normalize).

use crate::{jid_decode, jid_encode};

pub const OFFICIAL_BIZ_JID: &str = "16505361212@c.us";
pub const SERVER_JID: &str = "server@c.us";
pub const PSA_WID: &str = "0@c.us";
pub const STORIES_JID: &str = "status@broadcast";
pub const LOCATION_BROADCAST_JID: &str = "location@broadcast";
pub const META_AI_JID: &str = "13135550002@c.us";

pub fn get_server_from_domain_type(initial: &str, domain_type: u32) -> &str {
    match domain_type {
        1 => "lid",
        128 => "hosted",
        129 => "hosted.lid",
        _ => initial,
    }
}

pub fn are_jids_same_user(left: &str, right: &str) -> bool {
    jid_decode(left).map(|d| d.user) == jid_decode(right).map(|d| d.user)
}

pub fn is_jid_meta_ai(jid: &str) -> bool {
    jid.ends_with("@bot")
}

pub fn is_pn_user(jid: &str) -> bool {
    jid.ends_with("@s.whatsapp.net")
}

pub fn is_lid_user(jid: &str) -> bool {
    jid.ends_with("@lid")
}

pub fn is_jid_broadcast(jid: &str) -> bool {
    jid.ends_with("@broadcast")
}

pub fn is_jid_group(jid: &str) -> bool {
    jid.ends_with("@g.us")
}

pub fn is_jid_newsletter(jid: &str) -> bool {
    jid.ends_with("@newsletter")
}

pub fn is_hosted_pn_user(jid: &str) -> bool {
    jid.ends_with("@hosted")
}

pub fn is_hosted_lid_user(jid: &str) -> bool {
    jid.ends_with("@hosted.lid")
}

pub fn is_jid_bot(jid: &str) -> bool {
    if !jid.ends_with("@c.us") {
        return false;
    }
    let user = jid.split('@').next().unwrap_or("");
    is_bot_phone(user)
}

fn is_bot_phone(user: &str) -> bool {
    let bytes = user.as_bytes();
    if bytes.len() == 11 && user.starts_with("1313555") {
        return bytes[7..].iter().all(u8::is_ascii_digit);
    }
    if bytes.len() == 11 && user.starts_with("131655500") {
        return bytes[9..].iter().all(u8::is_ascii_digit);
    }
    false
}

pub fn transfer_device(from_jid: &str, to_jid: &str) -> String {
    let device = jid_decode(from_jid).and_then(|d| d.device).unwrap_or(0);
    let Some(target) = jid_decode(to_jid) else {
        return jid_encode("", "", None, None);
    };
    let device = if device == 0 { None } else { Some(device) };
    jid_encode(&target.user, &target.server, device, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jid_predicates() {
        assert!(is_pn_user("628111@s.whatsapp.net"));
        assert!(is_lid_user("777@lid"));
        assert!(is_jid_group("123@g.us"));
        assert!(is_jid_broadcast("status@broadcast"));
        assert!(is_jid_newsletter("123@newsletter"));
        assert!(is_hosted_pn_user("x@hosted"));
        assert!(is_hosted_lid_user("x@hosted.lid"));
        assert!(is_jid_meta_ai("x@bot"));
        assert!(!is_pn_user("777@lid"));
    }

    #[test]
    fn reports_same_user() {
        assert!(are_jids_same_user(
            "628111:5@s.whatsapp.net",
            "628111@s.whatsapp.net"
        ));
        assert!(!are_jids_same_user(
            "628111@s.whatsapp.net",
            "628112@s.whatsapp.net"
        ));
    }

    #[test]
    fn transfers_device_across_jids() {
        assert_eq!(
            transfer_device("628111:5@s.whatsapp.net", "628222@s.whatsapp.net"),
            "628222:5@s.whatsapp.net"
        );
        assert_eq!(
            transfer_device("628111@s.whatsapp.net", "628222@s.whatsapp.net"),
            "628222@s.whatsapp.net"
        );
    }

    #[test]
    fn domain_type_server_lookup() {
        assert_eq!(get_server_from_domain_type("s.whatsapp.net", 1), "lid");
        assert_eq!(get_server_from_domain_type("s.whatsapp.net", 128), "hosted");
        assert_eq!(
            get_server_from_domain_type("s.whatsapp.net", 129),
            "hosted.lid"
        );
        assert_eq!(get_server_from_domain_type("g.us", 0), "g.us");
    }

    #[test]
    fn bot_phone_pattern() {
        assert!(is_jid_bot("13135550002@c.us"));
        assert!(is_jid_bot("13165550012@c.us"));
        assert!(!is_jid_bot("1313555000@c.us"));
        assert!(!is_jid_bot("628111@s.whatsapp.net"));
    }
}
