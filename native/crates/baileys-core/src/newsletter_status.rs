//! Port bagian murni dari `src/newsletter/status.js`:
//! validasi server id, parse ack, build node status/reaction/revoke, parse statuses.
//! Dekode payload status (proto.Message.decode) tetap di JS.

use serde_json::Value;

use crate::node_utils::{get_attr, get_binary_node_child, get_binary_node_children};
use crate::wabinary::{Content, Node};

pub const NEWSLETTER_STATUS_INTERACTIONS: [&str; 3] =
    ["question", "question_response", "question_reshare"];
pub const NEWSLETTER_STATUS_MEDIA_TYPES: [&str; 4] = ["audio", "gif", "image", "video"];
pub const NEWSLETTER_STATUS_WEB_MEDIA_TYPES: [&str; 2] = ["image", "video"];
pub const NEWSLETTER_STATUS_CONTENT_TYPES: [&str; 3] = ["text", "media", "reaction"];
pub const NEWSLETTER_STATUS_EDIT_REACTION_REVOKE: &str = "7";
pub const NEWSLETTER_STATUS_EDIT_ADMIN_REVOKE: &str = "8";
pub const NEWSLETTER_STATUS_ACK_CLASS: &str = "status";
pub const NEWSLETTER_SERVER_ID_MIN: f64 = 99.0;
pub const NEWSLETTER_SERVER_ID_MAX: f64 = 2147476647.0;

pub fn is_present_str(value: Option<&str>) -> bool {
    value.is_some_and(|text| !text.is_empty())
}

pub fn is_present_json(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

pub fn is_jid_newsletter(jid: &str) -> bool {
    jid.ends_with("@newsletter")
}

/// `String(value)` versi JS untuk nilai JSON sederhana.
pub fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => js_number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}

pub fn js_number_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value == f64::INFINITY {
        return "Infinity".to_string();
    }
    if value == f64::NEG_INFINITY {
        return "-Infinity".to_string();
    }
    if value == value.trunc() && value.abs() < 1e21 {
        return format!("{}", value as i64);
    }
    format!("{value}")
}

/// `Number(value)` versi JS untuk string (dipakai `toNewsletterServerId`).
pub fn js_number_from_str(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    if let Some(rest) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return i64::from_str_radix(rest, 16)
            .map(|value| value as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(rest) = trimmed
        .strip_prefix("0b")
        .or_else(|| trimmed.strip_prefix("0B"))
    {
        return i64::from_str_radix(rest, 2)
            .map(|value| value as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(rest) = trimmed
        .strip_prefix("0o")
        .or_else(|| trimmed.strip_prefix("0O"))
    {
        return i64::from_str_radix(rest, 8)
            .map(|value| value as f64)
            .unwrap_or(f64::NAN);
    }
    match trimmed {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

fn json_stringify(value: &Value) -> String {
    match value {
        Value::Number(number) => js_number_to_string(number.as_f64().unwrap_or(f64::NAN)),
        _ => serde_json::to_string(value).unwrap_or_else(|_| "undefined".to_string()),
    }
}

pub fn to_newsletter_server_id(value: &Value, label: Option<&str>) -> Result<String, String> {
    let parsed = match value {
        Value::Number(number) => number.as_f64().unwrap_or(f64::NAN),
        other => js_number_from_str(&js_string(other)),
    };
    if !parsed.is_finite()
        || parsed.fract() != 0.0
        || parsed < NEWSLETTER_SERVER_ID_MIN
        || parsed > NEWSLETTER_SERVER_ID_MAX
    {
        let label = label
            .map(|label| format!(" for {label}"))
            .unwrap_or_default();
        return Err(format!(
            "{} is not a newsletter server id{}; the server accepts {}..{}, and you get one from newsletterFetchMessages or a sent status",
            json_stringify(value),
            label,
            NEWSLETTER_SERVER_ID_MIN as i64,
            NEWSLETTER_SERVER_ID_MAX as i64
        ));
    }
    Ok(format!("{}", parsed as i64))
}

/// `parseInt(text, 10)` versi JS.
pub fn js_parse_int10(text: &str) -> f64 {
    let trimmed = text.trim_start();
    let mut chars = trimmed.char_indices();
    let mut sign = 1.0;
    let mut start = 0;
    if let Some((_, first)) = chars.next() {
        if first == '-' {
            sign = -1.0;
            start = 1;
        } else if first == '+' {
            start = 1;
        }
    }
    let digits: String = trimmed[start..]
        .chars()
        .take_while(|char| char.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    match digits.parse::<f64>() {
        Ok(value) => sign * value,
        Err(_) => f64::NAN,
    }
}

pub fn read_int_attr(attrs: &[(String, String)], key: &str) -> Option<f64> {
    let value = attrs
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)?;
    if value.is_empty() {
        return None;
    }
    let parsed = js_parse_int10(value);
    if parsed.is_finite() {
        Some(parsed)
    } else {
        None
    }
}

fn attr(attrs: &[(String, String)], key: &str) -> Option<String> {
    attrs
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.clone())
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusAck {
    pub class: Option<String>,
    pub from: Option<String>,
    pub id: Option<String>,
    pub t: Option<f64>,
    pub server_id: Option<f64>,
    pub edit: Option<String>,
    pub error: Option<String>,
    pub application_error: Option<f64>,
    pub backoff: Option<f64>,
}

pub fn parse_newsletter_status_ack(
    node: &Node,
    jid: Option<&str>,
    message_id: Option<&str>,
) -> Result<StatusAck, String> {
    if node.tag != "ack" {
        return Err(format!(
            "Newsletter status expected <ack>, got <{}>",
            node.tag
        ));
    }
    let attrs = &node.attrs;
    if let Some(class) = attr(attrs, "class") {
        if class != NEWSLETTER_STATUS_ACK_CLASS {
            return Err(format!(
                "Newsletter status ack has class \"{class}\", expected \"{NEWSLETTER_STATUS_ACK_CLASS}\""
            ));
        }
    }
    if is_present_str(message_id) {
        if let Some(id) = attr(attrs, "id") {
            if id != message_id.unwrap() {
                return Err(format!(
                    "Newsletter status ack id mismatch: {id} != {}",
                    message_id.unwrap()
                ));
            }
        }
    }
    if is_present_str(jid) {
        if let Some(from) = attr(attrs, "from") {
            if from != jid.unwrap() {
                return Err(format!(
                    "Newsletter status ack from mismatch: {from} != {}",
                    jid.unwrap()
                ));
            }
        }
    }

    Ok(StatusAck {
        class: attr(attrs, "class"),
        from: attr(attrs, "from"),
        id: attr(attrs, "id"),
        t: read_int_attr(attrs, "t"),
        server_id: read_int_attr(attrs, "server_id"),
        edit: attr(attrs, "edit"),
        error: attr(attrs, "error").filter(|value| !value.is_empty()),
        application_error: read_int_attr(attrs, "application_error"),
        backoff: read_int_attr(attrs, "backoff"),
    })
}

fn assert_interaction(interaction_type: Option<&str>) -> Result<(), String> {
    if let Some(interaction_type) = interaction_type {
        if !NEWSLETTER_STATUS_INTERACTIONS.contains(&interaction_type) {
            return Err(format!(
                "Unsupported newsletter status interaction: {interaction_type}"
            ));
        }
    }
    Ok(())
}

fn assert_media_type(media_type: Option<&str>) -> Result<(), String> {
    if let Some(media_type) = media_type {
        if !NEWSLETTER_STATUS_MEDIA_TYPES.contains(&media_type) {
            return Err(format!(
                "Unsupported newsletter status media type: {media_type}"
            ));
        }
    }
    Ok(())
}

fn assert_newsletter_jid(jid: &str) -> Result<(), String> {
    if !is_jid_newsletter(jid) {
        return Err("Newsletter status target must be a @newsletter JID".to_string());
    }
    Ok(())
}

pub fn build_meta_node(
    interaction_type: Option<&str>,
    parent_server_id: Option<&Value>,
    response_server_id: Option<&Value>,
    ai_content: bool,
) -> Result<Option<Node>, String> {
    assert_interaction(interaction_type)?;

    let mut attrs: Vec<(String, String)> = Vec::new();
    if let Some(interaction_type) = interaction_type {
        attrs.push(("interaction_type".to_string(), interaction_type.to_string()));
        if interaction_type == "question_reshare" {
            if !is_present_json(parent_server_id) {
                return Err("question_reshare requires parentServerId".to_string());
            }
            if !is_present_json(response_server_id) {
                return Err("question_reshare requires responseServerId".to_string());
            }
            attrs.push((
                "parent_server_id".to_string(),
                to_newsletter_server_id(parent_server_id.unwrap(), Some("parentServerId"))?,
            ));
            attrs.push((
                "response_server_id".to_string(),
                js_string(response_server_id.unwrap()),
            ));
        } else if interaction_type == "question_response" && is_present_json(response_server_id) {
            attrs.push((
                "response_server_id".to_string(),
                js_string(response_server_id.unwrap()),
            ));
        }
    }

    if interaction_type.is_none() && !ai_content {
        return Ok(None);
    }

    Ok(Some(Node {
        tag: "meta".to_string(),
        attrs,
        content: if ai_content {
            Content::Children(vec![Node {
                tag: "ai_content".to_string(),
                attrs: vec![],
                content: Content::None,
            }])
        } else {
            Content::None
        },
    }))
}

pub struct StatusNodeOptions<'a> {
    pub jid: &'a str,
    pub payload: &'a [u8],
    pub message_id: &'a str,
    pub media_type: Option<&'a str>,
    pub media_id: Option<&'a Value>,
    pub media_handle: Option<&'a Value>,
    pub parent_server_id: Option<&'a Value>,
    pub response_server_id: Option<&'a Value>,
    pub interaction_type: Option<&'a str>,
    pub ai_content: bool,
}

pub fn build_newsletter_status_node(options: &StatusNodeOptions<'_>) -> Result<Node, String> {
    assert_newsletter_jid(options.jid)?;
    if options.message_id.is_empty() {
        return Err("Newsletter status messageId is required".to_string());
    }
    assert_media_type(options.media_type)?;
    assert_interaction(options.interaction_type)?;

    let handle = if is_present_json(options.media_handle) {
        options.media_handle
    } else {
        options.media_id
    };
    if is_present_json(handle) && options.media_type.is_none() {
        return Err("mediaId requires a media newsletter status".to_string());
    }
    if options.media_type.is_some() && !is_present_json(handle) {
        return Err(
            "Native newsletter status media requires the media handle returned by the newsletter upload"
                .to_string(),
        );
    }
    if options.interaction_type == Some("question_reshare") && options.media_type.is_none() {
        return Err("question_reshare requires media".to_string());
    }
    if options.interaction_type == Some("question_response") {
        if options.media_type.is_some() {
            return Err("question_response is published as a text status".to_string());
        }
        if !is_present_json(options.parent_server_id) {
            return Err("question_response requires parentServerId".to_string());
        }
    }

    let mut attrs: Vec<(String, String)> = vec![
        ("to".to_string(), options.jid.to_string()),
        ("id".to_string(), options.message_id.to_string()),
        (
            "type".to_string(),
            if options.media_type.is_some() {
                "media"
            } else {
                "text"
            }
            .to_string(),
        ),
    ];
    if let Some(handle) = handle {
        if options.media_type.is_some() {
            attrs.push(("media_id".to_string(), js_string(handle)));
        }
    }
    if options.interaction_type == Some("question_response") {
        attrs.push((
            "server_id".to_string(),
            to_newsletter_server_id(options.parent_server_id.unwrap(), Some("parentServerId"))?,
        ));
    }

    let plaintext_attrs = match options.media_type {
        Some(media_type) => vec![("mediatype".to_string(), media_type.to_string())],
        None => vec![],
    };
    let mut content = vec![Node {
        tag: "plaintext".to_string(),
        attrs: plaintext_attrs,
        content: Content::Bytes(options.payload.to_vec()),
    }];

    if let Some(meta_node) = build_meta_node(
        options.interaction_type,
        options.parent_server_id,
        options.response_server_id,
        options.ai_content,
    )? {
        content.push(meta_node);
    }

    Ok(Node {
        tag: "status".to_string(),
        attrs,
        content: Content::Children(content),
    })
}

pub fn build_newsletter_status_reaction_node(
    jid: &str,
    message_id: &str,
    parent_server_id: &Value,
    reaction: Option<&str>,
) -> Result<Node, String> {
    assert_newsletter_jid(jid)?;
    if message_id.is_empty() {
        return Err("Newsletter status reaction messageId is required".to_string());
    }
    if !is_present_json(Some(parent_server_id)) {
        return Err("Newsletter status reaction requires parentServerId".to_string());
    }

    let is_revoke = !is_present_str(reaction);
    let mut attrs: Vec<(String, String)> = vec![
        ("to".to_string(), jid.to_string()),
        ("id".to_string(), message_id.to_string()),
        (
            "server_id".to_string(),
            to_newsletter_server_id(parent_server_id, Some("parentServerId"))?,
        ),
        ("type".to_string(), "reaction".to_string()),
    ];
    if is_revoke {
        attrs.push((
            "edit".to_string(),
            NEWSLETTER_STATUS_EDIT_REACTION_REVOKE.to_string(),
        ));
    }

    Ok(Node {
        tag: "status".to_string(),
        attrs,
        content: Content::Children(vec![Node {
            tag: "reaction".to_string(),
            attrs: if is_revoke {
                vec![]
            } else {
                vec![("code".to_string(), reaction.unwrap().to_string())]
            },
            content: Content::None,
        }]),
    })
}

pub fn build_newsletter_status_revoke_node(jid: &str, status_id: &str) -> Result<Node, String> {
    assert_newsletter_jid(jid)?;
    if status_id.is_empty() {
        return Err("Newsletter status revoke requires the status id".to_string());
    }

    Ok(Node {
        tag: "status".to_string(),
        attrs: vec![
            ("to".to_string(), jid.to_string()),
            ("id".to_string(), status_id.to_string()),
            ("type".to_string(), "text".to_string()),
            (
                "edit".to_string(),
                NEWSLETTER_STATUS_EDIT_ADMIN_REVOKE.to_string(),
            ),
        ],
        content: Content::Children(vec![Node {
            tag: "plaintext".to_string(),
            attrs: vec![],
            content: Content::None,
        }]),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdminProfile {
    pub id: Option<String>,
    pub name: Option<String>,
    pub picture_id: Option<String>,
    pub picture_direct_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReactionCount {
    pub code: Option<String>,
    pub count: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusNode {
    pub id: Option<String>,
    pub server_id: Option<f64>,
    pub t: Option<f64>,
    pub is_sender: bool,
    pub r#type: Option<String>,
    pub edit: Option<String>,
    pub media_type: Option<String>,
    pub interaction_type: Option<String>,
    pub reaction: Option<String>,
    pub admin_profile: Option<AdminProfile>,
    pub paid_partnership: bool,
    pub ai_content: bool,
    pub edit_timestamp: Option<f64>,
    pub original_timestamp: Option<f64>,
    pub reaction_counts: Option<Vec<ReactionCount>>,
    pub views_count: Option<f64>,
    pub responses_count: Option<f64>,
}

fn parse_status_admin_profile(meta: &Node) -> Option<AdminProfile> {
    let admin_profile = get_binary_node_child(meta, "admin_profile")?;
    let name = get_binary_node_child(admin_profile, "name");
    let picture = get_binary_node_child(admin_profile, "picture");
    let name_text = name.and_then(|name| match &name.content {
        Content::Text(text) => Some(text.clone()),
        Content::Bytes(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    });
    Some(AdminProfile {
        id: get_attr(admin_profile, "id").map(str::to_string),
        name: name_text,
        picture_id: picture
            .and_then(|picture| get_attr(picture, "id"))
            .map(str::to_string),
        picture_direct_path: picture
            .and_then(|picture| get_attr(picture, "direct_path"))
            .map(str::to_string),
    })
}

pub fn parse_status_node(status: &Node) -> StatusNode {
    let plaintext = get_binary_node_child(status, "plaintext");
    let reaction = get_binary_node_child(status, "reaction");
    let meta = get_binary_node_child(status, "meta");
    let reactions = get_binary_node_child(status, "reactions");
    let views_count = get_binary_node_child(status, "views_count");
    let responses_count = get_binary_node_child(status, "responses_count");
    StatusNode {
        id: get_attr(status, "id").map(str::to_string),
        server_id: read_int_attr(&status.attrs, "server_id"),
        t: read_int_attr(&status.attrs, "t"),
        is_sender: get_attr(status, "is_sender") == Some("true"),
        r#type: get_attr(status, "type").map(str::to_string),
        edit: get_attr(status, "edit").map(str::to_string),
        media_type: plaintext
            .and_then(|plaintext| get_attr(plaintext, "mediatype"))
            .map(str::to_string),
        interaction_type: meta
            .and_then(|meta| get_attr(meta, "interaction_type"))
            .map(str::to_string),
        reaction: reaction.map(|reaction| get_attr(reaction, "code").unwrap_or("").to_string()),
        admin_profile: meta.and_then(parse_status_admin_profile),
        paid_partnership: meta
            .map(|meta| get_binary_node_child(meta, "paid_partnership").is_some())
            .unwrap_or(false),
        ai_content: meta
            .map(|meta| get_binary_node_child(meta, "ai_content").is_some())
            .unwrap_or(false),
        edit_timestamp: meta.and_then(|meta| read_int_attr(&meta.attrs, "msg_edit_t")),
        original_timestamp: meta.and_then(|meta| read_int_attr(&meta.attrs, "original_msg_t")),
        reaction_counts: reactions.map(|reactions| {
            get_binary_node_children(reactions, "reaction")
                .into_iter()
                .map(|entry| ReactionCount {
                    code: get_attr(entry, "code").map(str::to_string),
                    count: read_int_attr(&entry.attrs, "count"),
                })
                .collect()
        }),
        views_count: views_count.and_then(|node| read_int_attr(&node.attrs, "count")),
        responses_count: responses_count.and_then(|node| read_int_attr(&node.attrs, "count")),
    }
}

fn children_tags(node: &Node) -> String {
    match &node.content {
        Content::Children(children) => children
            .iter()
            .map(|child| child.tag.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatusesResponse {
    pub jid: Option<String>,
    pub t: Option<f64>,
    pub statuses: Vec<StatusNode>,
}

pub fn parse_newsletter_statuses_response(node: &Node) -> Result<StatusesResponse, String> {
    let statuses = get_binary_node_child(node, "statuses").ok_or_else(|| {
        format!(
            "Newsletter statuses response has no <statuses> child, got [{}]",
            children_tags(node)
        )
    })?;

    Ok(StatusesResponse {
        jid: get_attr(statuses, "jid").map(str::to_string),
        t: read_int_attr(&statuses.attrs, "t"),
        statuses: get_binary_node_children(statuses, "status")
            .into_iter()
            .map(parse_status_node)
            .collect(),
    })
}

pub fn parse_newsletter_status_updates_response(node: &Node) -> Result<StatusesResponse, String> {
    let updates = get_binary_node_child(node, "status_updates").ok_or_else(|| {
        format!(
            "Newsletter status updates response has no <status_updates> child, got [{}]",
            children_tags(node)
        )
    })?;
    parse_newsletter_statuses_response(updates)
}

pub fn with_newsletter_status_attribution(content: &Value) -> Value {
    // StatusAttribution.Type.NEWSLETTER_STATUS = 9
    let mut base = content.clone();
    let mut context = serde_json::Map::new();
    context.insert(
        "statusAttributions".to_string(),
        serde_json::json!([{ "type": 9 }]),
    );
    context.insert(
        "featureEligibilities".to_string(),
        serde_json::json!({ "canBeReshared": true }),
    );
    if let Some(existing) = content
        .get("contextInfo")
        .and_then(|value| value.as_object())
    {
        for (key, value) in existing {
            context.insert(key.clone(), value.clone());
        }
    }
    if let Some(object) = base.as_object_mut() {
        object.insert("contextInfo".to_string(), Value::Object(context));
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(tag: &str, attrs: &[(&str, &str)], children: Vec<Node>) -> Node {
        Node {
            tag: tag.to_string(),
            attrs: attrs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            content: if children.is_empty() {
                Content::None
            } else {
                Content::Children(children)
            },
        }
    }

    #[test]
    fn server_ids_validated_like_js() {
        assert_eq!(
            to_newsletter_server_id(&serde_json::json!(99), None).unwrap(),
            "99"
        );
        assert_eq!(
            to_newsletter_server_id(&serde_json::json!(" 123 "), None).unwrap(),
            "123"
        );
        let error = to_newsletter_server_id(&serde_json::json!("abc"), Some("before")).unwrap_err();
        assert!(error.starts_with("\"abc\" is not a newsletter server id for before;"));
        assert!(to_newsletter_server_id(&serde_json::json!(98), None).is_err());
        assert!(to_newsletter_server_id(&serde_json::json!(2147476648i64), None).is_err());
        assert!(to_newsletter_server_id(&serde_json::json!(1.5), None).is_err());
    }

    #[test]
    fn ack_parsing_and_validation() {
        let ack = node(
            "ack",
            &[
                ("class", "status"),
                ("id", "ABC"),
                ("from", "1@newsletter"),
                ("t", "1700"),
                ("server_id", "123"),
            ],
            vec![],
        );
        let parsed = parse_newsletter_status_ack(&ack, Some("1@newsletter"), Some("ABC")).unwrap();
        assert_eq!(parsed.server_id, Some(123.0));
        assert_eq!(parsed.t, Some(1700.0));
        assert!(parse_newsletter_status_ack(&ack, None, Some("XYZ")).is_err());
        assert!(parse_newsletter_status_ack(&node("iq", &[], vec![]), None, None).is_err());
        let bad_class = node("ack", &[("class", "message")], vec![]);
        assert!(parse_newsletter_status_ack(&bad_class, None, None).is_err());
    }

    #[test]
    fn builds_status_nodes() {
        let payload = [1u8, 2, 3];
        let status = build_newsletter_status_node(&StatusNodeOptions {
            jid: "1@newsletter",
            payload: &payload,
            message_id: "ID1",
            media_type: None,
            media_id: None,
            media_handle: None,
            parent_server_id: None,
            response_server_id: None,
            interaction_type: None,
            ai_content: false,
        })
        .unwrap();
        assert_eq!(status.tag, "status");
        assert_eq!(
            status.attrs,
            vec![
                ("to".to_string(), "1@newsletter".to_string()),
                ("id".to_string(), "ID1".to_string()),
                ("type".to_string(), "text".to_string())
            ]
        );

        let reaction = build_newsletter_status_reaction_node(
            "1@newsletter",
            "ID2",
            &serde_json::json!(100),
            Some("👍"),
        )
        .unwrap();
        assert_eq!(
            reaction.attrs[3],
            ("type".to_string(), "reaction".to_string())
        );
        let revoke = build_newsletter_status_reaction_node(
            "1@newsletter",
            "ID3",
            &serde_json::json!(100),
            None,
        )
        .unwrap();
        assert!(revoke.attrs.iter().any(|(k, v)| k == "edit" && v == "7"));

        let admin = build_newsletter_status_revoke_node("1@newsletter", "ID4").unwrap();
        assert!(admin.attrs.iter().any(|(k, v)| k == "edit" && v == "8"));

        assert!(build_newsletter_status_node(&StatusNodeOptions {
            jid: "1@s.whatsapp.net",
            payload: &payload,
            message_id: "ID1",
            media_type: None,
            media_id: None,
            media_handle: None,
            parent_server_id: None,
            response_server_id: None,
            interaction_type: None,
            ai_content: false,
        })
        .is_err());
    }

    #[test]
    fn parses_statuses_response() {
        let statuses = node(
            "statuses",
            &[("jid", "1@newsletter"), ("t", "42")],
            vec![node(
                "status",
                &[
                    ("id", "A"),
                    ("server_id", "123"),
                    ("is_sender", "true"),
                    ("type", "text"),
                ],
                vec![
                    node("plaintext", &[("mediatype", "image")], vec![]),
                    node(
                        "meta",
                        &[("interaction_type", "question")],
                        vec![node("ai_content", &[], vec![])],
                    ),
                    node("views_count", &[("count", "7")], vec![]),
                ],
            )],
        );
        let response = node("iq", &[], vec![statuses]);
        let parsed = parse_newsletter_statuses_response(&response).unwrap();
        assert_eq!(parsed.jid.as_deref(), Some("1@newsletter"));
        assert_eq!(parsed.t, Some(42.0));
        assert_eq!(parsed.statuses.len(), 1);
        assert_eq!(parsed.statuses[0].server_id, Some(123.0));
        assert!(parsed.statuses[0].is_sender);
        assert_eq!(parsed.statuses[0].media_type.as_deref(), Some("image"));
        assert_eq!(
            parsed.statuses[0].interaction_type.as_deref(),
            Some("question")
        );
        assert!(parsed.statuses[0].ai_content);
        assert_eq!(parsed.statuses[0].views_count, Some(7.0));
    }
}
