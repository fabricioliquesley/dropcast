//! Conversão de documentos com o Pandoc.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::process::{Invocation, ProcessError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Typst,
    Markdown,
}

impl OutputFormat {
    fn pandoc_name(self) -> &'static str {
        match self {
            OutputFormat::Typst => "typst",
            OutputFormat::Markdown => "markdown",
        }
    }
}

/// Lê DOCX e escreve os formatos usados pelo pipeline.
pub trait DocumentConverter {
    /// Grava em `ast` o AST JSON do documento e extrai as mídias para `media/` na
    /// pasta de `ast`, com caminhos relativos a ela.
    fn read_docx(&self, docx: &Path, ast: &Path, cancel: &CancelToken) -> Result<(), ProcessError>;

    /// Converte um AST JSON para o formato pedido.
    fn write(
        &self,
        ast: &Path,
        format: OutputFormat,
        output: &Path,
        cancel: &CancelToken,
    ) -> Result<(), ProcessError>;
}

/// Executável do Pandoc, incluído no app ou indicado no `config.toml`.
#[derive(Debug, Clone)]
pub struct Pandoc {
    pub program: PathBuf,
    pub timeout: Duration,
}

impl Pandoc {
    fn run(
        &self,
        args: Vec<OsString>,
        output: &Path,
        cancel: &CancelToken,
    ) -> Result<(), ProcessError> {
        let folder = output.parent().unwrap_or(Path::new(".")).to_path_buf();
        Invocation {
            program: &self.program,
            args,
            folder,
            timeout: self.timeout,
        }
        .run(cancel)
    }
}

impl DocumentConverter for Pandoc {
    fn read_docx(&self, docx: &Path, ast: &Path, cancel: &CancelToken) -> Result<(), ProcessError> {
        let args = vec![
            "--from=docx".into(),
            "--to=json".into(),
            // `.` mantém os caminhos relativos à pasta de trabalho: `./media/...`.
            "--extract-media=.".into(),
            "--output".into(),
            ast.into(),
            docx.into(),
        ];
        self.run(args, ast, cancel)
    }

    fn write(
        &self,
        ast: &Path,
        format: OutputFormat,
        output: &Path,
        cancel: &CancelToken,
    ) -> Result<(), ProcessError> {
        let args = vec![
            "--from=json".into(),
            format!("--to={}", format.pandoc_name()).into(),
            "--output".into(),
            output.into(),
            ast.into(),
        ];
        self.run(args, output, cancel)
    }
}
