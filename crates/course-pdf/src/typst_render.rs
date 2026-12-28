//! Composição de uma parte com o Typst, segundo o contrato do template.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::process::{Invocation, ProcessError};
use crate::split::{Part, PartKind};

/// Template usado quando o `config.toml` não indica outro.
pub const DEFAULT_TEMPLATE: &str = include_str!("../assets/template.typ");

/// Definições que o Pandoc pressupõe ao escrever fragmentos Typst.
const PANDOC_PRELUDE: &str = "\
#let horizontalRule = line(start: (25%, 0%), end: (75%, 0%))
#let horizontalrule = horizontalRule
#let divider = if \"divider\" in std { std.divider } else { () => horizontalRule }
";

/// Compila um arquivo Typst para PDF.
pub trait Typesetter {
    /// `source` só pode referenciar arquivos da própria pasta.
    fn compile(&self, source: &Path, pdf: &Path, cancel: &CancelToken) -> Result<(), ProcessError>;
}

/// Executável do Typst, incluído no app ou indicado no `config.toml`.
#[derive(Debug, Clone)]
pub struct Typst {
    pub program: PathBuf,
    pub timeout: Duration,
}

impl Typesetter for Typst {
    fn compile(&self, source: &Path, pdf: &Path, cancel: &CancelToken) -> Result<(), ProcessError> {
        let folder = source.parent().unwrap_or(Path::new(".")).to_path_buf();
        let args: Vec<OsString> = vec![
            "compile".into(),
            "--root".into(),
            folder.clone().into(),
            // O formato padrão cita o trecho-fonte, que é conteúdo do curso (RF-13).
            "--diagnostic-format=short".into(),
            source.into(),
            pdf.into(),
        ];
        Invocation {
            program: &self.program,
            args,
            folder,
            timeout: self.timeout,
        }
        .run(cancel)
    }
}

/// Corpo escrito pelo Pandoc, precedido das definições de que ele depende.
pub(crate) fn body_source(pandoc_output: &str) -> String {
    format!("{PANDOC_PRELUDE}\n{pandoc_output}")
}

/// Arquivo principal da parte: aplica `parte` do template ao corpo.
pub(crate) fn main_source(part: &Part, template_file: &str, body_file: &str) -> String {
    let (kind, position) = match part.kind {
        PartKind::Opening => ("abertura", "none".to_owned()),
        PartKind::Lesson { position } => ("lição", position.to_string()),
    };
    let title = part.title.as_deref().map_or("none".to_owned(), quote);
    format!(
        "#import {}: parte\n\
         #show: parte.with(tipo: {}, titulo: {title}, posicao: {position})\n\
         #include {}\n",
        quote(template_file),
        quote(kind),
        quote(body_file),
    )
}

/// Literal de string Typst.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(kind: PartKind, title: Option<&str>) -> Part {
        Part {
            kind,
            title: title.map(str::to_owned),
            index: 0,
            blocks: Vec::new(),
        }
    }

    #[test]
    fn lesson_passes_type_title_and_position() {
        let lesson = part(PartKind::Lesson { position: 3 }, Some(r#"A "B" C:\d #x"#));
        let source = main_source(&lesson, "template.typ", "corpo.typ");
        assert!(source.contains(r#"tipo: "lição", titulo: "A \"B\" C:\\d #x", posicao: 3"#));
        assert!(source.contains(r#"#include "corpo.typ""#));
    }

    #[test]
    fn opening_has_neither_title_nor_position() {
        let source = main_source(&part(PartKind::Opening, None), "t.typ", "c.typ");
        assert!(source.contains(r#"tipo: "abertura", titulo: none, posicao: none"#));
    }
}
