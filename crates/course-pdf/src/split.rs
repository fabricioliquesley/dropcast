//! Divisão do documento em abertura e lições (RF-05, RF-06).

use crate::ast::Block;
use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// Conteúdo anterior ao primeiro `Título 1`; não recebe número.
    Opening,
    /// `position` conta as lições a partir de 1, na ordem de origem.
    Lesson { position: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub kind: PartKind,
    /// Texto original do `Título 1`; ausente na abertura.
    pub title: Option<String>,
    /// Ordem de origem no documento; é a única chave de ordenação (RF-08).
    pub index: usize,
    pub blocks: Vec<Block>,
}

impl Part {
    /// Identificação da parte em mensagens, como `Lição “Uso”`.
    pub fn label(&self) -> String {
        match &self.title {
            Some(title) => format!("Lição “{title}”"),
            None => "Abertura".to_owned(),
        }
    }
}

/// Partes do curso na ordem de origem, com pelo menos uma lição.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub parts: Vec<Part>,
}

impl Plan {
    /// Divide os blocos em cada `Título 1` de primeiro nível do documento.
    ///
    /// `cover` abre a abertura e nunca conta como lição.
    pub fn new(cover: Vec<Block>, blocks: Vec<Block>) -> Result<Self, Error> {
        let mut opening = cover;
        let mut lessons: Vec<(String, Vec<Block>)> = Vec::new();
        for block in blocks {
            match (block.lesson_title(), lessons.last_mut()) {
                (Some(title), _) => lessons.push((title, vec![block])),
                (None, Some((_, lesson))) => lesson.push(block),
                (None, None) => opening.push(block),
            }
        }
        if lessons.is_empty() {
            return Err(Error::NoLessons);
        }
        Ok(Self::assemble(opening, lessons))
    }

    fn assemble(opening: Vec<Block>, lessons: Vec<(String, Vec<Block>)>) -> Self {
        let mut parts = Vec::with_capacity(lessons.len() + 1);
        if opening.iter().any(Block::has_content) {
            parts.push(Part {
                kind: PartKind::Opening,
                title: None,
                index: 0,
                blocks: opening,
            });
        }
        for (offset, (title, blocks)) in lessons.into_iter().enumerate() {
            parts.push(Part {
                kind: PartKind::Lesson {
                    position: offset + 1,
                },
                title: Some(title),
                index: parts.len(),
                blocks,
            });
        }
        Self { parts }
    }

    pub fn lesson_count(&self) -> usize {
        let is_lesson = |part: &&Part| matches!(part.kind, PartKind::Lesson { .. });
        self.parts.iter().filter(is_lesson).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn heading(level: u8, text: &str) -> Block {
        Block(json!({"t": "Header", "c": [level, ["", [], []], [{"t": "Str", "c": text}]]}))
    }

    fn paragraph(text: &str) -> Block {
        Block(json!({"t": "Para", "c": [{"t": "Str", "c": text}]}))
    }

    fn titles(plan: &Plan) -> Vec<Option<&str>> {
        plan.parts.iter().map(|p| p.title.as_deref()).collect()
    }

    #[test]
    fn splits_opening_and_lessons_keeping_subtitles_inside() {
        let plan = Plan::new(
            vec![],
            vec![
                paragraph("Apresentação"),
                heading(1, "Lição 01 — Instalação"),
                heading(2, "Requisitos"),
                heading(1, "Uso"),
                paragraph("fim"),
            ],
        )
        .unwrap();
        assert_eq!(
            titles(&plan),
            [None, Some("Lição 01 — Instalação"), Some("Uso")]
        );
        assert_eq!(plan.parts[1].blocks.len(), 2);
        assert_eq!(plan.parts[2].kind, PartKind::Lesson { position: 2 });
        assert_eq!(plan.lesson_count(), 2);
    }

    #[test]
    fn blank_paragraphs_before_the_first_lesson_make_no_opening() {
        let plan = Plan::new(vec![], vec![paragraph(" "), heading(1, "A")]).unwrap();
        assert_eq!(titles(&plan), [Some("A")]);
        assert_eq!(plan.parts[0].index, 0);
    }

    #[test]
    fn order_follows_the_source_not_numbers_in_titles() {
        let plan = Plan::new(
            vec![],
            vec![heading(1, "10"), heading(1, "2"), heading(1, "1")],
        )
        .unwrap();
        assert_eq!(titles(&plan), [Some("10"), Some("2"), Some("1")]);
        let indexes: Vec<usize> = plan.parts.iter().map(|p| p.index).collect();
        assert_eq!(indexes, [0, 1, 2]);
    }

    #[test]
    fn document_without_lessons_explains_how_to_mark_them() {
        let error = Plan::new(vec![], vec![heading(2, "Sub"), paragraph("# x")]).unwrap_err();
        assert!(error.to_string().contains("Título 1"));
    }
}
