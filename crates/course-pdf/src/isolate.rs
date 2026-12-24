//! Torna uma parte compilável sozinha: links e mídias não podem depender das outras.

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::ast::Block;

/// Remove links internos cujo destino ficou em outra parte e normaliza os caminhos
/// das mídias.
///
/// O Typst recusa um link para rótulo inexistente, então um sumário do Word ou uma
/// referência a outra lição derrubaria a compilação. O texto do link é mantido.
pub fn isolate(blocks: &mut [Block]) {
    let mut anchors = HashSet::new();
    blocks.iter().for_each(|b| collect_ids(&b.0, &mut anchors));
    blocks.iter_mut().for_each(|b| rewrite(&mut b.0, &anchors));
}

fn collect_ids(node: &Value, ids: &mut HashSet<String>) {
    let content = &node["c"];
    let attributes = match node["t"].as_str() {
        Some("Header") => &content[1],
        Some("Span" | "Div") => &content[0],
        _ => &Value::Null,
    };
    if let Some(id) = attributes[0].as_str().filter(|id| !id.is_empty()) {
        ids.insert(id.to_owned());
    }
    children(node).for_each(|child| collect_ids(child, ids));
}

fn children(node: &Value) -> Box<dyn Iterator<Item = &Value> + '_> {
    match node {
        Value::Array(items) => Box::new(items.iter()),
        Value::Object(fields) => Box::new(fields.values()),
        _ => Box::new(std::iter::empty()),
    }
}

fn rewrite(node: &mut Value, anchors: &HashSet<String>) {
    match node["t"].as_str() {
        Some("Link") if is_dangling(&node["c"][2][0], anchors) => {
            let text = node["c"][1].take();
            *node = json!({"t": "Span", "c": [["", [], []], text]});
        }
        Some("Image") => normalize_separators(&mut node["c"][2][0]),
        _ => {}
    }
    match node {
        Value::Array(items) => items.iter_mut().for_each(|n| rewrite(n, anchors)),
        Value::Object(fields) => fields.values_mut().for_each(|n| rewrite(n, anchors)),
        _ => {}
    }
}

fn is_dangling(target: &Value, anchors: &HashSet<String>) -> bool {
    let anchor = target.as_str().and_then(|url| url.strip_prefix('#'));
    anchor.is_some_and(|id| !anchors.contains(id))
}

/// O Typst só aceita `/` como separador; no Windows o caminho pode vir com `\`.
fn normalize_separators(target: &mut Value) {
    if let Some(path) = target.as_str().filter(|path| !path.contains("://")) {
        *target = Value::String(path.replace('\\', "/"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(target: &str) -> Value {
        json!({"t": "Link", "c": [["", [], []], [{"t": "Str", "c": "texto"}], [target, ""]]})
    }

    fn isolated(inlines: Value) -> Value {
        let mut blocks = [Block(json!({"t": "Para", "c": inlines}))];
        isolate(&mut blocks);
        blocks[0].0["c"].clone()
    }

    #[test]
    fn link_to_another_part_becomes_plain_text() {
        let result = isolated(json!([link("#outra")]));
        assert_eq!(result[0]["t"], "Span");
        assert_eq!(result[0]["c"][1][0]["c"], "texto");
    }

    #[test]
    fn local_and_external_links_are_kept() {
        let anchor = json!({"t": "Span", "c": [["aqui", [], []], []]});
        let result = isolated(json!([anchor, link("#aqui"), link("https://a.b/#c")]));
        assert_eq!(result[1]["t"], "Link");
        assert_eq!(result[2]["t"], "Link");
    }

    #[test]
    fn windows_media_paths_use_forward_slashes() {
        let image = json!({"t": "Image", "c": [["", [], []], [], [".\\media\\a b.png", ""]]});
        assert_eq!(isolated(json!([image]))[0]["c"][2][0], "./media/a b.png");
    }
}
