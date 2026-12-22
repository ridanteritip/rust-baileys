//! Port of `src/messages/native-flow.js`.

pub const NATIVE_FLOW_NAMES: [&str; 30] = [
    "booking_confirmation",
    "order_details",
    "order_status",
    "payment_status",
    "payment_method",
    "payment_reminder",
    "message_with_link",
    "message_with_link_status",
    "quick_reply",
    "cta_call",
    "cta_url",
    "cta_catalog",
    "catalog_message",
    "payment_info",
    "cta_copy",
    "mixed",
    "galaxy_message",
    "cta_app",
    "call_permission_request",
    "payment_request",
    "api_signup",
    "inapp_signup",
    "form_message",
    "menu_options",
    "a2ui_reply_action",
    "account_authentication_request",
    "address_message",
    "mpm",
    "offer_payment_account",
    "br_payment_state",
];

static BUTTON_NAME_TO_FLOW: [(&str, &str); 34] = [
    ("review_and_pay", "order_details"),
    ("payment_info", "payment_info"),
    ("review_order", "order_status"),
    ("order_status", "order_status"),
    ("payment_status", "payment_status"),
    ("payment_method", "payment_method"),
    ("open_webview", "message_with_link"),
    ("message_with_link_status", "message_with_link_status"),
    ("cta_url", "cta_url"),
    ("cta_call", "cta_call"),
    ("quick_reply", "quick_reply"),
    ("catalog_message", "catalog_message"),
    ("cta_catalog", "cta_catalog"),
    ("cta_copy", "cta_copy"),
    ("galaxy_message", "galaxy_message"),
    ("payment_reminder", "payment_reminder"),
    ("booking_confirmation", "booking_confirmation"),
    ("call_permission_request", "call_permission_request"),
    ("payment_request", "payment_request"),
    ("api_signup", "api_signup"),
    ("inapp_signup", "inapp_signup"),
    ("cta_app", "cta_app"),
    ("form_message", "form_message"),
    (
        "account_authentication_request",
        "account_authentication_request",
    ),
    ("address_message", "address_message"),
    ("mpm", "mpm"),
    ("send_location", "send_location"),
    (
        "wa_payment_transaction_details",
        "wa_payment_transaction_details",
    ),
    (
        "automated_greeting_message_view_catalog",
        "automated_greeting_message_view_catalog",
    ),
    ("booking_status", "booking_confirmation"),
    ("menu_options", "menu_options"),
    ("a2ui_reply_action", "a2ui_reply_action"),
    ("offer_payment_account", "offer_payment_account"),
    ("br_payment_state", "br_payment_state"),
];

pub const WEB_SUPPORTED_INTERACTIVE_FLOWS: [&str; 15] = [
    "quick_reply",
    "cta_call",
    "cta_url",
    "cta_catalog",
    "catalog_message",
    "cta_copy",
    "galaxy_message",
    "order_status",
    "payment_reminder",
    "booking_confirmation",
    "payment_request",
    "api_signup",
    "inapp_signup",
    "cta_app",
    "form_message",
];

pub const NATIVE_FLOW_BUTTON_LIMIT_QUICK_REPLY: usize = 10;
pub const NATIVE_FLOW_BUTTON_LIMIT_OTHER: usize = 3;

pub const IN_THREAD_AUTH_STATUS: [&str; 4] = [
    "VERIFIED",
    "VERIFICATION_FAILED",
    "INTERACTION_CANCELED",
    "UNSUPPORTED",
];

pub struct AccountAuthenticationRequest {
    pub business_id: String,
    pub ttl_minutes: i64,
}

pub struct AccountAuthenticationResponse {
    pub business_scoped_passkey_hash: String,
    pub status: String,
}

pub fn account_authentication_request(
    business_id: Option<&str>,
    ttl_minutes: Option<i64>,
) -> Result<AccountAuthenticationRequest, String> {
    let business_id = business_id.ok_or("accountAuthenticationRequest requires a businessId")?;
    if business_id.trim().is_empty() {
        return Err("accountAuthenticationRequest requires a businessId".to_string());
    }
    match ttl_minutes {
        Some(ttl) if ttl > 0 => Ok(AccountAuthenticationRequest {
            business_id: business_id.to_string(),
            ttl_minutes: ttl,
        }),
        _ => Err("accountAuthenticationRequest requires a positive ttlMinutes integer".to_string()),
    }
}

pub fn account_authentication_response(
    business_scoped_passkey_hash: Option<&str>,
    status: Option<&str>,
) -> Result<AccountAuthenticationResponse, String> {
    let Some(hash) = business_scoped_passkey_hash.filter(|value| !value.trim().is_empty()) else {
        return Err(
            "accountAuthenticationResponse requires a businessScopedPasskeyHash".to_string(),
        );
    };
    let Some(status) = status.filter(|value| IN_THREAD_AUTH_STATUS.contains(value)) else {
        return Err(format!(
            "accountAuthenticationResponse status must be one of {}",
            IN_THREAD_AUTH_STATUS.join(", ")
        ));
    };
    Ok(AccountAuthenticationResponse {
        business_scoped_passkey_hash: hash.to_string(),
        status: status.to_string(),
    })
}

pub fn get_native_flow_name_by_button_name(name: &str) -> Option<&'static str> {
    BUTTON_NAME_TO_FLOW
        .iter()
        .find(|(button, _)| *button == name)
        .map(|(_, flow)| *flow)
}

pub fn is_web_supported_button_name(name: &str) -> bool {
    match get_native_flow_name_by_button_name(name) {
        Some(flow) => WEB_SUPPORTED_INTERACTIVE_FLOWS.contains(&flow),
        None => false,
    }
}

pub struct NativeFlowCheck {
    pub ok: bool,
    pub limit: usize,
    pub problems: Vec<String>,
    pub unsupported: Vec<String>,
}

pub fn check_native_flow_buttons(buttons: &[Option<&str>]) -> NativeFlowCheck {
    let mut problems = Vec::new();
    if buttons.is_empty() {
        return NativeFlowCheck {
            ok: true,
            limit: NATIVE_FLOW_BUTTON_LIMIT_OTHER,
            problems,
            unsupported: Vec::new(),
        };
    }
    let first_is_quick_reply = buttons.first().and_then(|button| *button) == Some("quick_reply");
    let limit = if first_is_quick_reply {
        NATIVE_FLOW_BUTTON_LIMIT_QUICK_REPLY
    } else {
        NATIVE_FLOW_BUTTON_LIMIT_OTHER
    };
    if buttons.len() > limit {
        problems.push(format!(
            "WhatsApp Web renders at most {limit} buttons when the first one is {}, got {}",
            if first_is_quick_reply {
                "quick_reply"
            } else {
                "not quick_reply"
            },
            buttons.len()
        ));
    }
    let mut unsupported: Vec<String> = Vec::new();
    for button in buttons {
        let supported = button.map(is_web_supported_button_name).unwrap_or(false);
        if !supported {
            let name = button.unwrap_or("undefined").to_string();
            if !unsupported.contains(&name) {
                unsupported.push(name);
            }
        }
    }
    for name in &unsupported {
        problems.push(format!(
            "\"{name}\" is not a native flow WhatsApp Web or iOS can render, only Android shows it"
        ));
    }
    let mixes_kinds = buttons
        .iter()
        .skip(1)
        .any(|button| (*button == Some("quick_reply")) != first_is_quick_reply);
    if mixes_kinds {
        problems.push(
            "quick_reply buttons cannot be mixed with other button types in one message"
                .to_string(),
        );
    }
    NativeFlowCheck {
        ok: problems.is_empty(),
        limit,
        problems,
        unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_button_names_to_flows() {
        assert_eq!(
            get_native_flow_name_by_button_name("review_and_pay"),
            Some("order_details")
        );
        assert_eq!(get_native_flow_name_by_button_name("constructor"), None);
        assert!(is_web_supported_button_name("quick_reply"));
        assert!(!is_web_supported_button_name("menu_options"));
    }

    #[test]
    fn checks_button_lists() {
        let empty = check_native_flow_buttons(&[]);
        assert!(empty.ok);
        assert_eq!(empty.limit, 3);

        let quick_replies = vec![Some("quick_reply"); 4];
        let check = check_native_flow_buttons(&quick_replies);
        assert!(check.ok);
        assert_eq!(check.limit, 10);

        let too_many = vec![Some("cta_call"); 4];
        let check = check_native_flow_buttons(&too_many);
        assert!(!check.ok);
        assert!(check.problems[0].contains("at most 3 buttons"));

        let mixed = vec![Some("quick_reply"), Some("cta_call")];
        let check = check_native_flow_buttons(&mixed);
        assert!(check
            .problems
            .iter()
            .any(|problem| problem.contains("cannot be mixed")));
    }

    #[test]
    fn validates_account_authentication() {
        let ok = account_authentication_request(Some("biz"), Some(5)).expect("valid");
        assert_eq!(ok.business_id, "biz");
        assert!(account_authentication_request(Some(" "), Some(5)).is_err());
        assert!(account_authentication_request(Some("biz"), Some(0)).is_err());
        assert!(account_authentication_response(Some("hash"), Some("VERIFIED")).is_ok());
        assert!(account_authentication_response(Some("hash"), Some("NOPE")).is_err());
        assert!(account_authentication_response(None, Some("VERIFIED")).is_err());
    }
}
