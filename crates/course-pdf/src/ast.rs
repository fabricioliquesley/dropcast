//! Borda com o AST JSON do Pandoc. Fora daqui, o resto do crate só vê `Block`.

use serde_json::{json, Map, Value};

use crate::error::Error;

/// Metadados que o leitor DOCX do Pandoc retira do corpo quando o documento
/// começa com os estilos Título, Subtítulo, Autor, Data e Resumo do Word.
const COVER_FIELDS: [&str; 5] = ["title", "subtitle", "author", "date", "abstract"];

/// Um bloco do Pandoc (parágrafo, título, tabela…).
#[derive(Debug, Clone, PartialEq)]
pub struct Block(pub(crate) Value);

/// Documento lido pelo Pandoc.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    api_version: Value,
    /// Capa do Word. Fica separada porque seu título não é um `Título 1`.
    pub cover: Vec<Block>,
    pub blocks: Vec<Block>,
}

impl Document {
    /// Interpreta a saída de `pandoc -t json`, recuperando a capa dos metadados.
    pub fn parse(json: &str) -> Result<Self, Error> {
        let malformed = |detail: String| Error::MalformedDocument { detail };
        let mut root: Value = serde_json::from_str(json).map_err(|e| malformed(e.to_string()))?;
        // `get_mut` em vez de índice: indexar para escrita entra em pânico fora de um objeto.
        let mut take = |field: &str| root.get_mut(field).map(Value::take);
        let Some(api_version @ Value::Array(_)) = take("pandoc-api-version") else {
            return Err(malformed("campo `pandoc-api-version` ausente".into()));
        };
        let Some(Value::Array(body)) = take("blocks") else {
            return Err(malformed("campo `blocks` ausente".into()));
        };
        Ok(Self {
            api_version,
            cover: cover_blocks(&root["meta"]),
            blocks: body.into_iter().map(Block).collect(),
        })
    }

    /// Serializa um subconjunto de blocos como um documento Pandoc completo.
    pub fn json_with(&self, blocks: &[Block]) -> String {
        let blocks: Vec<&Value> = blocks.iter().map(|block| &block.0).collect();
        json!({
            "pandoc-api-version": self.api_version,
            "meta": Map::new(),
            "blocks": blocks,
        })
        .to_string()
    }
}

/// Sem isto a capa sumiria do PDF, pois metadados não entram em nenhuma parte (RF-06).
fn cover_blocks(meta: &Value) -> Vec<Block> {
    COVER_FIELDS
        .iter()
        .filter_map(|field| meta.get(field).map(|value| (*field, value)))
        .flat_map(|(field, value)| meta_blocks(field, value))
        .collect()
}

fn meta_blocks(field: &str, value: &Value) -> Vec<Block> {
    let content = &value["c"];
    match value["t"].as_str() {
        Some("MetaInlines") if field == "title" => {
            vec![Block(
                json!({"t": "Header", "c": [1, ["", [], []], content]}),
            )]
        }
        Some("MetaInlines") => vec![Block(json!({"t": "Para", "c": content}))],
        Some("MetaBlocks") => array(content).iter().cloned().map(Block).collect(),
        Some("MetaList") => array(content)
            .iter()
            .flat_map(|item| meta_blocks(field, item))
            .collect(),
        _ => Vec::new(),
    }
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

impl Block {
    /// Texto do título se o bloco for um `Título 1` com conteúdo.
    ///
    /// Um `Título 1` vazio é comum no Word (linha em branco com o estilo) e não
    /// inicia lição.
    pub fn lesson_title(&self) -> Option<String> {
        let is_level_one = self.0["t"] == "Header" && self.0["c"][0] == 1;
        (is_level_one && self.has_content()).then(|| plain_text(&self.0["c"][2]))
    }

    /// Se o bloco produz algo visível, e não só espaços ou âncoras.
    pub fn has_content(&self) -> bool {
        has_visible_node(&self.0)
    }
}

fn has_visible_node(node: &Value) -> bool {
    match node {
        Value::Array(items) => items.iter().any(has_visible_node),
        Value::Object(fields) => match fields.get("t").and_then(Value::as_str) {
            Some("Str") => fields["c"].as_str().is_some_and(|s| !s.trim().is_empty()),
            Some(
                "Image" | "Math" | "Code" | "CodeBlock" | "RawBlock" | "RawInline" | "Table"
                | "HorizontalRule",
            ) => true,
            _ => fields.values().any(has_visible_node),
        },
        _ => false,
    }
}

fn plain_text(inlines: &Value) -> String {
    let mut text = String::new();
    push_text(inlines, &mut text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn push_text(node: &Value, text: &mut String) {
    if let Value::Array(items) = node {
        items.iter().for_each(|item| push_text(item, text));
        return;
    }
    let content = &node["c"];
    match node["t"].as_str() {
        Some("Str") => text.push_str(content.as_str().unwrap_or_default()),
        Some("Space" | "SoftBreak" | "LineBreak") => text.push(' '),
        Some("Code" | "Math") => text.push_str(content[1].as_str().unwrap_or_default()),
        // Nota de rodapé não faz parte do título; `Image` só tem texto alternativo.
        Some("Note" | "Image") | None => {}
        Some(_) => push_text(content, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heading(level: u8, inlines: Value) -> Block {
        Block(json!({"t": "Header", "c": [level, ["id", [], []], inlines]}))
    }

    #[test]
    fn title_text_flattens_formatting_and_skips_notes() {
        let block = heading(
            1,
            json!([
                {"t": "Str", "c": "Lição"}, {"t": "Space"},
                {"t": "Strong", "c": [{"t": "Str", "c": "01"}]}, {"t": "LineBreak"},
                {"t": "Code", "c": [["", [], []], "ls"]},
                {"t": "Note", "c": [{"t": "Para", "c": [{"t": "Str", "c": "nota"}]}]}
            ]),
        );
        assert_eq!(block.lesson_title().as_deref(), Some("Lição 01 ls"));
    }

    #[test]
    fn only_non_empty_level_one_headings_start_a_lesson() {
        let text = json!([{"t": "Str", "c": "x"}]);
        assert!(heading(2, text).lesson_title().is_none());
        assert!(heading(1, json!([])).lesson_title().is_none());
        assert!(heading(1, json!([{"t": "Space"}])).lesson_title().is_none());
    }

    #[test]
    fn anchors_and_spaces_are_not_content() {
        let anchor = json!({"t": "Para", "c": [
            {"t": "Span", "c": [["ancora", ["anchor"], []], []]}, {"t": "Space"}
        ]});
        assert!(!Block(anchor).has_content());
    }

    #[test]
    fn word_title_and_subtitle_become_the_cover() {
        let json = r#"{"pandoc-api-version":[1,23],"blocks":[],"meta":{
            "subtitle":{"t":"MetaInlines","c":[{"t":"Str","c":"Sub"}]},
            "title":{"t":"MetaInlines","c":[{"t":"Str","c":"Curso"}]}}}"#;
        let document = Document::parse(json).unwrap();
        assert_eq!(document.cover.len(), 2);
        assert_eq!(document.cover[0].0["t"], "Header");
        assert_eq!(document.cover[1].0["c"][0]["c"], "Sub");
    }

    #[test]
    fn unexpected_json_is_a_malformed_document() {
        for json in ["", "[]", "{}", r#"{"pandoc-api-version":[1]}"#] {
            let error = Document::parse(json).unwrap_err();
            assert!(matches!(error, Error::MalformedDocument { .. }), "{json}");
        }
    }
}
