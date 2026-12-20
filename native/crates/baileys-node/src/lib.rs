//! napi-rs bindings for rust-baileys — partial Rust rewrite of elaina-baileys.
//! Fork credit: elaina-baileys by RexxHayanasi — https://github.com/rexxzyid/elaina-baileys — @rexxhayanasidev/elaina-baileys
use napi_derive::napi;

use baileys_core::encode::{Content as EncodeContent, EncodeNode};
use baileys_core::wabinary::{Content, Node};
use indexmap::IndexMap;
use napi::bindgen_prelude::{Buffer, Either, Either3};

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
        Content::Children(children) => {
            Some(Either3::C(children.into_iter().map(node_to_js).collect()))
        }
    };
    BinaryNodeJs {
        tag: node.tag,
        attrs: node.attrs.into_iter().collect(),
        content,
    }
}

fn from_js(node: BinaryNodeJs) -> EncodeNode {
    let content = match node.content {
        None => EncodeContent::None,
        Some(Either3::A(text)) => EncodeContent::Text(text),
        Some(Either3::B(buf)) => EncodeContent::Bytes(buf.to_vec()),
        Some(Either3::C(children)) => {
            EncodeContent::Children(children.into_iter().map(from_js).collect())
        }
    };
    EncodeNode {
        tag: node.tag,
        attrs: node.attrs.into_iter().map(|(k, v)| (k, Some(v))).collect(),
        content,
    }
}

#[napi]
pub fn encode_binary_node(node: BinaryNodeJs) -> napi::Result<Buffer> {
    let node = from_js(node);
    baileys_core::encode::encode_binary_node(&node)
        .map(Buffer::from)
        .map_err(napi::Error::from_reason)
}

#[napi]
pub fn decode_binary_node(buf: Buffer) -> napi::Result<BinaryNodeJs> {
    let node =
        baileys_core::wabinary::decode_decompressed(&buf).map_err(napi::Error::from_reason)?;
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

#[napi]
pub fn audio_duration(buf: Buffer) -> Option<f64> {
    baileys_core::audio_duration::audio_duration(&buf)
}

use baileys_core::wam::{encode_wam as wam_encode_core, WamBinaryInfo, WamEvent, WamValue};

fn wam_value_from_json(value: &serde_json::Value) -> Result<WamValue, String> {
    Ok(match value {
        serde_json::Value::Null => WamValue::Null,
        serde_json::Value::Bool(flag) => WamValue::Bool(*flag),
        serde_json::Value::Number(number) => {
            WamValue::Num(number.as_f64().ok_or("number out of range")?)
        }
        serde_json::Value::String(text) => WamValue::Text(text.clone()),
        _ => return Err("unsupported value".to_string()),
    })
}

fn wam_fields_from_json(
    value: Option<&serde_json::Value>,
) -> Result<Vec<(String, WamValue)>, String> {
    let Some(serde_json::Value::Object(map)) = value else {
        return Ok(Vec::new());
    };
    map.iter()
        .map(|(key, val)| Ok((key.clone(), wam_value_from_json(val)?)))
        .collect()
}

fn wam_from_json(value: &serde_json::Value) -> Result<WamBinaryInfo, String> {
    let protocol_version = value
        .get("protocolVersion")
        .and_then(|val| val.as_u64())
        .ok_or("protocolVersion")? as u8;
    let sequence = value
        .get("sequence")
        .and_then(|val| val.as_u64())
        .ok_or("sequence")? as u16;
    let events_json = value
        .get("events")
        .and_then(|val| val.as_array())
        .ok_or("events")?;
    let mut events = Vec::with_capacity(events_json.len());
    for item in events_json {
        let Some(entry) = item.as_object().and_then(|map| map.iter().next()) else {
            return Err("event entry".to_string());
        };
        events.push(WamEvent {
            name: entry.0.clone(),
            props: wam_fields_from_json(entry.1.get("props"))?,
            globals: wam_fields_from_json(entry.1.get("globals"))?,
        });
    }
    Ok(WamBinaryInfo {
        protocol_version,
        sequence,
        events,
    })
}

#[napi]
pub fn encode_wam(binary_info: serde_json::Value) -> napi::Result<Buffer> {
    let info = wam_from_json(&binary_info).map_err(napi::Error::from_reason)?;
    wam_encode_core(&info)
        .map(Buffer::from)
        .map_err(napi::Error::from_reason)
}

#[napi(object)]
pub struct NativeFlowCheckJs {
    pub ok: bool,
    pub limit: u32,
    pub problems: Vec<String>,
    pub unsupported: Vec<String>,
}

#[napi]
pub fn native_flow_name_by_button_name(name: String) -> Option<String> {
    baileys_core::native_flow::get_native_flow_name_by_button_name(&name).map(str::to_string)
}

#[napi]
pub fn is_web_supported_button_name(name: String) -> bool {
    baileys_core::native_flow::is_web_supported_button_name(&name)
}

#[napi]
pub fn check_native_flow_buttons(buttons: serde_json::Value) -> napi::Result<NativeFlowCheckJs> {
    let array = buttons
        .as_array()
        .ok_or_else(|| napi::Error::from_reason("buttons must be an array"))?;
    let names: Vec<Option<&str>> = array.iter().map(|item| item.as_str()).collect();
    let check = baileys_core::native_flow::check_native_flow_buttons(&names);
    Ok(NativeFlowCheckJs {
        ok: check.ok,
        limit: check.limit as u32,
        problems: check.problems,
        unsupported: check.unsupported,
    })
}

#[napi(object)]
pub struct VoiceWakeMatchJs {
    pub phrase: String,
    pub normalized_phrase: String,
    pub normalized_transcript: String,
}

#[napi]
pub fn normalize_voice_text(value: String) -> String {
    baileys_core::voice::normalize_voice_text(&value)
}

#[napi]
pub fn match_voice_wake_phrase(
    transcript: String,
    phrases: Vec<String>,
) -> Option<VoiceWakeMatchJs> {
    baileys_core::voice::match_voice_wake_phrase(&transcript, &phrases).map(|found| {
        VoiceWakeMatchJs {
            phrase: found.phrase,
            normalized_phrase: found.normalized_phrase,
            normalized_transcript: found.normalized_transcript,
        }
    })
}

#[napi]
pub fn remove_voice_wake_phrase(transcript: String, wake_phrase: String) -> String {
    baileys_core::voice::remove_voice_wake_phrase(&transcript, &wake_phrase)
}

use baileys_core::node_utils as wb_utils;
use baileys_core::wabinary::{Content as WbContent, Node as WbNode};

fn wb_node_from_json(value: &serde_json::Value) -> Result<WbNode, String> {
    let tag = value
        .get("tag")
        .and_then(|val| val.as_str())
        .ok_or("node tag")?
        .to_string();
    let mut attrs = Vec::new();
    if let Some(serde_json::Value::Object(map)) = value.get("attrs") {
        for (key, val) in map {
            let text = match val {
                serde_json::Value::String(text) => text.clone(),
                serde_json::Value::Null => continue,
                other => other.to_string(),
            };
            attrs.push((key.clone(), text));
        }
    }
    let content = match value.get("content") {
        None | Some(serde_json::Value::Null) => WbContent::None,
        Some(serde_json::Value::String(text)) => WbContent::Text(text.clone()),
        Some(serde_json::Value::Array(items)) => {
            if !items.is_empty() && items.iter().all(|item| item.is_number()) {
                WbContent::Bytes(
                    items
                        .iter()
                        .map(|item| item.as_u64().unwrap_or(0) as u8)
                        .collect(),
                )
            } else {
                let mut children = Vec::with_capacity(items.len());
                for item in items {
                    children.push(wb_node_from_json(item)?);
                }
                WbContent::Children(children)
            }
        }
        _ => WbContent::None,
    };
    Ok(WbNode {
        tag,
        attrs,
        content,
    })
}

#[napi]
pub fn binary_node_to_string(node: serde_json::Value, indent: Option<u32>) -> napi::Result<String> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    Ok(wb_utils::binary_node_to_string(
        &node,
        indent.unwrap_or(0) as usize,
    ))
}

#[napi]
pub fn get_binary_node_child_string(
    node: serde_json::Value,
    child_tag: String,
) -> napi::Result<Option<String>> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    Ok(wb_utils::get_binary_node_child_string(&node, &child_tag))
}

#[napi]
pub fn get_binary_node_child_uint(
    node: serde_json::Value,
    child_tag: String,
    length: u32,
) -> napi::Result<Option<f64>> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    Ok(wb_utils::get_binary_node_child_uint(
        &node,
        &child_tag,
        length as usize,
    ))
}

#[napi]
pub fn reduce_binary_node_to_dictionary(
    node: serde_json::Value,
    tag: String,
) -> napi::Result<serde_json::Value> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    let dict = wb_utils::reduce_binary_node_to_dictionary(&node, &tag);
    let mut map = serde_json::Map::new();
    for (key, value) in dict {
        match value {
            Some(value) => {
                map.insert(key, serde_json::Value::String(value));
            }
            None => {
                map.insert(key, serde_json::Value::Null);
            }
        }
    }
    Ok(serde_json::Value::Object(map))
}

use baileys_core::internal_generics as js_generics;

#[napi]
pub fn get_key_author(key: serde_json::Value, me_id: Option<String>) -> String {
    js_generics::get_key_author(&key, &me_id.unwrap_or_else(|| "me".to_string()))
}

#[napi]
pub fn is_string_null_or_empty(value: serde_json::Value) -> bool {
    js_generics::is_string_null_or_empty(&value)
}

#[napi]
pub fn unpad_random_max16(buffer: Buffer) -> napi::Result<Buffer> {
    js_generics::unpad_random_max16(&buffer)
        .map(Buffer::from)
        .map_err(napi::Error::from_reason)
}

#[napi]
pub fn encode_big_endian(value: f64, length: Option<u32>) -> Buffer {
    Buffer::from(js_generics::encode_big_endian(
        value,
        length.unwrap_or(4) as usize,
    ))
}

#[napi]
pub fn unix_timestamp_seconds(millis: f64) -> i32 {
    js_generics::unix_timestamp_seconds(millis)
}

#[napi]
pub fn get_status_from_receipt_type(receipt_type: Option<String>) -> Option<u32> {
    js_generics::get_status_from_receipt_type(receipt_type.as_deref())
}

#[napi]
pub fn get_call_status_from_node(node: serde_json::Value) -> String {
    let tag = node
        .get("tag")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let reason = node
        .get("attrs")
        .and_then(|attrs| attrs.get("reason"))
        .and_then(|value| value.as_str());
    js_generics::get_call_status_from_node(tag, reason).to_string()
}

#[napi]
pub fn get_code_from_ws_error(error: serde_json::Value) -> i32 {
    let message = error.get("message").and_then(|value| value.as_str());
    let code = error.get("code").and_then(|value| value.as_str());
    js_generics::get_code_from_ws_error(message, code)
}

#[napi]
pub fn is_wa_business_platform(platform: String) -> bool {
    js_generics::is_wa_business_platform(&platform)
}

#[napi]
pub fn bytes_to_crockford(buffer: Buffer) -> String {
    js_generics::bytes_to_crockford(&buffer)
}

#[napi]
pub fn get_error_code_from_stream_error(
    node: serde_json::Value,
) -> napi::Result<serde_json::Value> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    let (reason, status_code) = js_generics::get_error_code_from_stream_error(&node);
    let status = if status_code.is_nan() {
        serde_json::Value::Null
    } else {
        serde_json::json!(status_code)
    };
    Ok(serde_json::json!({ "reason": reason, "statusCode": status }))
}

use baileys_core::newsletter_status as ns;

fn wb_node_to_json(node: &WbNode) -> serde_json::Value {
    let mut object = serde_json::Map::new();
    object.insert("tag".to_string(), node.tag.clone().into());
    let mut attrs = serde_json::Map::new();
    for (key, value) in &node.attrs {
        attrs.insert(key.clone(), value.clone().into());
    }
    object.insert("attrs".to_string(), attrs.into());
    match &node.content {
        WbContent::None => {}
        WbContent::Text(text) => {
            object.insert("content".to_string(), text.clone().into());
        }
        WbContent::Bytes(bytes) => {
            object.insert("content".to_string(), serde_json::json!(bytes));
        }
        WbContent::Children(children) => {
            object.insert(
                "content".to_string(),
                children
                    .iter()
                    .map(wb_node_to_json)
                    .collect::<Vec<_>>()
                    .into(),
            );
        }
    }
    object.into()
}

fn json_insert_string(
    map: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    value: Option<String>,
) {
    if let Some(value) = value {
        map.insert(key.to_string(), value.into());
    }
}

fn json_insert_number(
    map: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    value: Option<f64>,
) {
    if let Some(value) = value {
        map.insert(key.to_string(), serde_json::json!(value));
    }
}

#[napi]
pub fn to_newsletter_server_id(
    value: serde_json::Value,
    label: Option<String>,
) -> napi::Result<String> {
    ns::to_newsletter_server_id(&value, label.as_deref()).map_err(napi::Error::from_reason)
}

#[napi]
pub fn parse_newsletter_status_ack(
    node: serde_json::Value,
    jid: Option<String>,
    message_id: Option<String>,
) -> napi::Result<serde_json::Value> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    let ack = ns::parse_newsletter_status_ack(&node, jid.as_deref(), message_id.as_deref())
        .map_err(napi::Error::from_reason)?;
    let mut out = serde_json::Map::new();
    json_insert_string(&mut out, "class", ack.class);
    json_insert_string(&mut out, "from", ack.from);
    json_insert_string(&mut out, "id", ack.id);
    json_insert_number(&mut out, "t", ack.t);
    json_insert_number(&mut out, "serverId", ack.server_id);
    json_insert_string(&mut out, "edit", ack.edit);
    json_insert_string(&mut out, "error", ack.error);
    json_insert_number(&mut out, "applicationError", ack.application_error);
    json_insert_number(&mut out, "backoff", ack.backoff);
    Ok(out.into())
}

#[napi]
pub fn build_newsletter_status_node(
    options: serde_json::Value,
    payload: Option<Either<Buffer, String>>,
) -> napi::Result<serde_json::Value> {
    let jid = options
        .get("jid")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let message_id = options
        .get("messageId")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let payload = match payload {
        Some(Either::A(buffer)) => buffer.to_vec(),
        Some(Either::B(_)) => {
            return Err(napi::Error::from_reason(
                "Newsletter status payload must be a Uint8Array".to_string(),
            ));
        }
        None => {
            return Err(napi::Error::from_reason(
                "message path belum diport ke native; kirim payload".to_string(),
            ));
        }
    };
    let media_type = options.get("mediaType").and_then(|value| value.as_str());
    let media_id = options.get("mediaId");
    let media_handle = options.get("mediaHandle");
    let parent_server_id = options.get("parentServerId");
    let response_server_id = options.get("responseServerId");
    let interaction_type = options
        .get("interactionType")
        .and_then(|value| value.as_str());
    let ai_content = options
        .get("aiContent")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);

    let node = ns::build_newsletter_status_node(&ns::StatusNodeOptions {
        jid,
        payload: &payload,
        message_id,
        media_type,
        media_id,
        media_handle,
        parent_server_id,
        response_server_id,
        interaction_type,
        ai_content,
    })
    .map_err(napi::Error::from_reason)?;
    Ok(wb_node_to_json(&node))
}

#[napi]
pub fn build_newsletter_status_reaction_node(
    options: serde_json::Value,
) -> napi::Result<serde_json::Value> {
    let jid = options
        .get("jid")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let message_id = options
        .get("messageId")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let parent_server_id = options
        .get("parentServerId")
        .unwrap_or(&serde_json::Value::Null);
    let reaction = options.get("reaction").and_then(|value| value.as_str());
    let node =
        ns::build_newsletter_status_reaction_node(jid, message_id, parent_server_id, reaction)
            .map_err(napi::Error::from_reason)?;
    Ok(wb_node_to_json(&node))
}

#[napi]
pub fn build_newsletter_status_revoke_node(
    options: serde_json::Value,
) -> napi::Result<serde_json::Value> {
    let jid = options
        .get("jid")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let status_id = options
        .get("statusId")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let node = ns::build_newsletter_status_revoke_node(jid, status_id)
        .map_err(napi::Error::from_reason)?;
    Ok(wb_node_to_json(&node))
}

fn status_node_to_json(status: &ns::StatusNode) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    json_insert_string(&mut out, "id", status.id.clone());
    json_insert_number(&mut out, "serverId", status.server_id);
    json_insert_number(&mut out, "t", status.t);
    out.insert("isSender".to_string(), status.is_sender.into());
    json_insert_string(&mut out, "type", status.r#type.clone());
    json_insert_string(&mut out, "edit", status.edit.clone());
    json_insert_string(&mut out, "mediaType", status.media_type.clone());
    json_insert_string(&mut out, "interactionType", status.interaction_type.clone());
    json_insert_string(&mut out, "reaction", status.reaction.clone());
    if let Some(profile) = &status.admin_profile {
        let mut admin = serde_json::Map::new();
        json_insert_string(&mut admin, "id", profile.id.clone());
        json_insert_string(&mut admin, "name", profile.name.clone());
        json_insert_string(&mut admin, "pictureId", profile.picture_id.clone());
        json_insert_string(
            &mut admin,
            "pictureDirectPath",
            profile.picture_direct_path.clone(),
        );
        out.insert("adminProfile".to_string(), admin.into());
    }
    out.insert(
        "paidPartnership".to_string(),
        status.paid_partnership.into(),
    );
    out.insert("aiContent".to_string(), status.ai_content.into());
    json_insert_number(&mut out, "editTimestamp", status.edit_timestamp);
    json_insert_number(&mut out, "originalTimestamp", status.original_timestamp);
    if let Some(counts) = &status.reaction_counts {
        let entries = counts
            .iter()
            .map(|entry| {
                let mut item = serde_json::Map::new();
                json_insert_string(&mut item, "code", entry.code.clone());
                json_insert_number(&mut item, "count", entry.count);
                serde_json::Value::Object(item)
            })
            .collect::<Vec<_>>();
        out.insert("reactionCounts".to_string(), entries.into());
    }
    json_insert_number(&mut out, "viewsCount", status.views_count);
    json_insert_number(&mut out, "responsesCount", status.responses_count);
    out.into()
}

fn statuses_response_to_json(response: &ns::StatusesResponse) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    json_insert_string(&mut out, "jid", response.jid.clone());
    json_insert_number(&mut out, "t", response.t);
    out.insert(
        "statuses".to_string(),
        response
            .statuses
            .iter()
            .map(status_node_to_json)
            .collect::<Vec<_>>()
            .into(),
    );
    out.into()
}

#[napi]
pub fn parse_newsletter_statuses_response(
    node: serde_json::Value,
) -> napi::Result<serde_json::Value> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    let response =
        ns::parse_newsletter_statuses_response(&node).map_err(napi::Error::from_reason)?;
    Ok(statuses_response_to_json(&response))
}

#[napi]
pub fn parse_newsletter_status_updates_response(
    node: serde_json::Value,
) -> napi::Result<serde_json::Value> {
    let node = wb_node_from_json(&node).map_err(napi::Error::from_reason)?;
    let response =
        ns::parse_newsletter_status_updates_response(&node).map_err(napi::Error::from_reason)?;
    Ok(statuses_response_to_json(&response))
}
