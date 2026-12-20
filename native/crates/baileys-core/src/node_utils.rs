//! Port of `src/WABinary/generic-utils.js` — accessor node murni.
//! (`getBizBinaryNode` / `getBinaryNodeMessages` tidak diport: butuh proto/Message JS.)

use crate::wabinary::{Content, Node};

pub fn get_attr<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    node.attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

pub fn children_of(node: &Node) -> &[Node] {
    match &node.content {
        Content::Children(items) => items,
        _ => &[],
    }
}

pub fn get_binary_node_children<'a>(node: &'a Node, child_tag: &str) -> Vec<&'a Node> {
    children_of(node)
        .iter()
        .filter(|child| child.tag == child_tag)
        .collect()
}

pub fn get_binary_node_child<'a>(node: &'a Node, child_tag: &str) -> Option<&'a Node> {
    children_of(node)
        .iter()
        .find(|child| child.tag == child_tag)
}

pub fn get_binary_node_child_buffer<'a>(node: &'a Node, child_tag: &str) -> Option<&'a [u8]> {
    match &get_binary_node_child(node, child_tag)?.content {
        Content::Bytes(bytes) => Some(bytes.as_slice()),
        _ => None,
    }
}

pub fn get_binary_node_child_string(node: &Node, child_tag: &str) -> Option<String> {
    match &get_binary_node_child(node, child_tag)?.content {
        Content::Bytes(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Content::Text(text) => Some(text.clone()),
        _ => None,
    }
}

pub fn buffer_to_uint(bytes: &[u8], length: usize) -> f64 {
    let mut value = 0.0f64;
    for i in 0..length {
        let Some(byte) = bytes.get(i) else {
            return f64::NAN;
        };
        value = 256.0 * value + *byte as f64;
    }
    value
}

pub fn get_binary_node_child_uint(node: &Node, child_tag: &str, length: usize) -> Option<f64> {
    let buffer = get_binary_node_child_buffer(node, child_tag)?;
    Some(buffer_to_uint(buffer, length))
}

pub struct NodeError {
    pub message: String,
    pub code: f64,
}

pub fn assert_node_error_free(node: &Node) -> Result<(), NodeError> {
    if let Some(err_node) = get_binary_node_child(node, "error") {
        let message = get_attr(err_node, "text")
            .filter(|text| !text.is_empty())
            .unwrap_or("Unknown error")
            .to_string();
        let code = match get_attr(err_node, "code") {
            None => f64::NAN,
            Some(code) if code.trim().is_empty() => 0.0,
            Some(code) => code.trim().parse::<f64>().unwrap_or(f64::NAN),
        };
        return Err(NodeError { message, code });
    }
    Ok(())
}

pub fn reduce_binary_node_to_dictionary(node: &Node, tag: &str) -> Vec<(String, Option<String>)> {
    let mut dict: Vec<(String, Option<String>)> = Vec::new();
    for child in get_binary_node_children(node, tag) {
        let key = match get_attr(child, "name") {
            Some(name) => name.to_string(),
            None => get_attr(child, "config_code")
                .unwrap_or("undefined")
                .to_string(),
        };
        let value = get_attr(child, "value")
            .filter(|value| !value.is_empty())
            .or_else(|| get_attr(child, "config_value"))
            .map(str::to_string);
        match dict.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, slot)) => *slot = value,
            None => dict.push((key, value)),
        }
    }
    dict
}

fn tabs(count: usize) -> String {
    "\t".repeat(count)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn content_to_string(content: &Content, level: usize) -> String {
    match content {
        Content::None => String::new(),
        Content::Text(text) if text.is_empty() => String::new(),
        Content::Text(text) => format!("{}{text}", tabs(level)),
        Content::Bytes(bytes) => format!("{}{}", tabs(level), hex(bytes)),
        Content::Children(children) => children
            .iter()
            .map(|child| {
                format!(
                    "{}{}",
                    tabs(level + 1),
                    binary_node_to_string(child, level + 1)
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

pub fn binary_node_to_string(node: &Node, indent: usize) -> String {
    let children = content_to_string(&node.content, indent + 1);
    let attrs = node
        .attrs
        .iter()
        .map(|(key, value)| format!("{key}='{value}'"))
        .collect::<Vec<_>>()
        .join(" ");
    let tag = format!("<{} {}", node.tag, attrs);
    if children.is_empty() {
        format!("{tag}/>")
    } else {
        format!("{tag}>\n{children}\n{}</{}>", tabs(indent), node.tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(tag: &str, attrs: &[(&str, &str)], content: Content) -> Node {
        Node {
            tag: tag.to_string(),
            attrs: attrs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            content,
        }
    }

    fn sample() -> Node {
        node(
            "iq",
            &[("id", "1"), ("type", "get")],
            Content::Children(vec![
                node(
                    "query",
                    &[("xmlns", "w:sync")],
                    Content::Children(vec![node("count", &[], Content::Bytes(vec![1, 2]))]),
                ),
                node("error", &[("code", "401"), ("text", "nope")], Content::None),
            ]),
        )
    }

    #[test]
    fn finds_children_and_content() {
        let root = sample();
        assert_eq!(get_binary_node_children(&root, "x").len(), 0);
        let query = get_binary_node_child(&root, "query").expect("query");
        assert_eq!(get_attr(query, "xmlns"), Some("w:sync"));
        assert_eq!(
            get_binary_node_child_string(&root, "query"),
            None // content-nya children, bukan text/bytes
        );
        let count = get_binary_node_child(query, "count").expect("count");
        assert_eq!(get_binary_node_child_uint(query, "count", 2), Some(258.0));
        assert_eq!(
            get_binary_node_child_uint(query, "count", 3).map(f64::is_nan),
            Some(true)
        );
        assert_eq!(buffer_to_uint(&[], 0), 0.0);
        let _ = count;
    }

    #[test]
    fn asserts_errors() {
        let root = sample();
        let err = assert_node_error_free(&root).err().expect("error");
        assert_eq!(err.message, "nope");
        assert_eq!(err.code, 401.0);
        let ok = node("ok", &[], Content::None);
        assert!(assert_node_error_free(&ok).is_ok());
    }

    #[test]
    fn reduces_dictionary() {
        let root = node(
            "props",
            &[],
            Content::Children(vec![
                node("prop", &[("name", "a"), ("value", "1")], Content::None),
                node(
                    "prop",
                    &[("name", "b"), ("config_value", "2")],
                    Content::None,
                ),
                node(
                    "prop",
                    &[("config_code", "999"), ("value", "3")],
                    Content::None,
                ),
                node("prop", &[("name", "a"), ("value", "4")], Content::None),
            ]),
        );
        let dict = reduce_binary_node_to_dictionary(&root, "prop");
        assert_eq!(
            dict,
            vec![
                ("a".to_string(), Some("4".to_string())),
                ("b".to_string(), Some("2".to_string())),
                ("999".to_string(), Some("3".to_string())),
            ]
        );
    }

    #[test]
    fn formats_nodes_like_js() {
        let root = node(
            "iq",
            &[("id", "1")],
            Content::Children(vec![node("ping", &[], Content::None)]),
        );
        assert_eq!(
            binary_node_to_string(&root, 0),
            "<iq id='1'>\n\t\t<ping />\n</iq>"
        );
        assert_eq!(
            binary_node_to_string(&node("ping", &[], Content::None), 0),
            "<ping />"
        );
    }
}
