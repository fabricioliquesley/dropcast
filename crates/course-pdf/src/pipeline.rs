//! Orquestra a conversão: DOCX → partes → PDFs → consolidado → publicação.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::ast::{Block, Document};
use crate::cancel::CancelToken;
use crate::config::Settings;
use crate::error::{Error, Stage, Tool};
use crate::isolate::isolate;
use crate::merge::PdfMerger;
use crate::pandoc::{DocumentConverter, OutputFormat};
use crate::process::ProcessError;
use crate::publish::{publish, Overwrite};
use crate::retention::{retain, Completeness};
use crate::split::{Part, PartKind, Plan};
use crate::typst_render::{body_source, main_source, Typesetter};

const TEMPLATE_FILE: &str = "template.typ";

#[derive(Debug, Clone)]
pub struct Request {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub overwrite: Overwrite,
}

/// Implementações usadas pelo pipeline; nos testes são fakes.
#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub converter: &'a dyn DocumentConverter,
    pub typesetter: &'a dyn Typesetter,
    pub merger: &'a dyn PdfMerger,
}

/// Etapa em andamento, para exibição (RF-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    Reading,
    Opening,
    Lesson {
        position: usize,
        total: usize,
        title: String,
    },
    Merging,
    Publishing,
}

impl fmt::Display for Progress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Progress::Reading => f.write_str("Lendo o documento"),
            Progress::Opening => f.write_str("Abertura"),
            Progress::Lesson {
                position,
                total,
                title,
            } => write!(f, "Lição {position} de {total} — {title}"),
            Progress::Merging => f.write_str("Reunindo as partes"),
            Progress::Publishing => f.write_str("Salvando o PDF"),
        }
    }
}

/// Resultado de uma execução. A retenção é relatada à parte porque uma falha ao
/// guardar intermediários não invalida um PDF já publicado.
#[derive(Debug)]
pub struct Report {
    pub outcome: Result<(), Error>,
    pub retained: Option<Result<PathBuf, Error>>,
}

/// Converte o curso e publica o PDF. Bloqueia até terminar, falhar ou ser cancelado.
pub fn convert(
    request: &Request,
    settings: &Settings,
    tools: Tools<'_>,
    cancel: &CancelToken,
    on_progress: &dyn Fn(Progress),
) -> Report {
    let workspace = match TempDir::with_prefix("course-pdf-") {
        Ok(workspace) => workspace,
        Err(source) => {
            let outcome = Err(workspace_error(&std::env::temp_dir(), source));
            return Report {
                outcome,
                retained: None,
            };
        }
    };
    let run = Run {
        request,
        settings,
        tools,
        cancel,
        on_progress,
        folder: workspace.path(),
    };
    let outcome = run.execute();
    log_outcome(&outcome);
    let retained = run.retain(&outcome);
    Report { outcome, retained }
}

/// Só etapa e tipo de resultado: títulos e caminhos são dados do usuário.
fn log_outcome(outcome: &Result<(), Error>) {
    match outcome {
        Ok(()) => tracing::info!("conversão concluída"),
        Err(Error::Cancelled) => tracing::info!("conversão cancelada"),
        Err(error) => tracing::error!(stage = ?error.stage(), "conversão falhou"),
    }
}

fn workspace_error(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        stage: Stage::Conversion,
        action: "usar a pasta de trabalho",
        path: path.to_path_buf(),
        source,
    }
}

struct Run<'a> {
    request: &'a Request,
    settings: &'a Settings,
    tools: Tools<'a>,
    cancel: &'a CancelToken,
    on_progress: &'a dyn Fn(Progress),
    folder: &'a Path,
}

impl Run<'_> {
    fn execute(&self) -> Result<(), Error> {
        self.report(Progress::Reading)?;
        let document = self.read_document()?;
        let plan = Plan::new(document.cover.clone(), document.blocks.clone())?;
        tracing::info!(parts = plan.parts.len(), "documento dividido");
        self.write_file(TEMPLATE_FILE, &self.settings.template)?;
        let total = plan.lesson_count();
        let mut pdfs = Vec::with_capacity(plan.parts.len());
        for part in plan.parts {
            self.report(part_progress(&part, total))?;
            pdfs.push(self.render(&document, part)?);
        }
        self.report(Progress::Merging)?;
        let merged = self.folder.join("consolidado.pdf");
        self.tools.merger.merge(&pdfs, &merged)?;
        self.report(Progress::Publishing)?;
        let request = self.request;
        publish(
            &merged,
            &request.destination,
            request.overwrite,
            self.cancel,
        )
    }

    /// Informa a etapa e é o ponto de cancelamento entre elas.
    fn report(&self, progress: Progress) -> Result<(), Error> {
        if self.cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        (self.on_progress)(progress);
        Ok(())
    }

    fn read_document(&self) -> Result<Document, Error> {
        let ast = self.folder.join("curso.json");
        self.tools
            .converter
            .read_docx(&self.request.source, &ast, self.cancel)
            .map_err(|e| Error::from_process(Tool::Pandoc, Stage::Conversion, None, e))?;
        let document = Document::parse(&self.read_file(&ast)?)?;
        let whole = [document.cover.as_slice(), &document.blocks].concat();
        self.write_markdown("curso", &document, &whole)
            .map_err(|e| Error::from_process(Tool::Pandoc, Stage::Conversion, None, e))?;
        Ok(document)
    }

    /// O Markdown não alimenta a compilação; só existe para a retenção (PRD §5).
    fn write_markdown(
        &self,
        name: &str,
        document: &Document,
        blocks: &[Block],
    ) -> Result<(), ProcessError> {
        if !self.settings.keep_intermediates {
            return Ok(());
        }
        let ast = self.folder.join(format!("{name}.json"));
        fs::write(&ast, document.json_with(blocks)).map_err(ProcessError::NotStarted)?;
        let output = self.folder.join(format!("{name}.md"));
        let converter = self.tools.converter;
        converter.write(&ast, OutputFormat::Markdown, &output, self.cancel)
    }

    /// Compila uma parte e devolve o caminho do seu PDF.
    fn render(&self, document: &Document, mut part: Part) -> Result<PathBuf, Error> {
        isolate(&mut part.blocks);
        let name = file_stem(&part);
        let label = part.label();
        let pandoc_failed =
            |e| Error::from_process(Tool::Pandoc, Stage::Rendering, Some(label.clone()), e);
        self.write_markdown(&name, document, &part.blocks)
            .map_err(pandoc_failed)?;

        let ast = self.write_file(&format!("{name}.json"), &document.json_with(&part.blocks))?;
        let body_file = format!("{name}-conteudo.typ");
        let body = self.folder.join(&body_file);
        self.tools
            .converter
            .write(&ast, OutputFormat::Typst, &body, self.cancel)
            .map_err(pandoc_failed)?;
        self.write_file(&body_file, &body_source(&self.read_file(&body)?))?;

        let main = main_source(&part, TEMPLATE_FILE, &body_file);
        let main = self.write_file(&format!("{name}.typ"), &main)?;
        let pdf = self.folder.join(format!("{name}.pdf"));
        self.tools
            .typesetter
            .compile(&main, &pdf, self.cancel)
            .map_err(|e| Error::from_process(Tool::Typst, Stage::Rendering, Some(label), e))?;
        Ok(pdf)
    }

    fn retain(&self, outcome: &Result<(), Error>) -> Option<Result<PathBuf, Error>> {
        if !self.settings.keep_intermediates {
            return None;
        }
        let completeness = match outcome {
            Ok(()) => Completeness::Complete,
            // O cancelamento descarta os intermediários mesmo com retenção (CA-08).
            Err(Error::Cancelled) => return None,
            Err(_) => Completeness::Incomplete,
        };
        Some(retain(self.folder, &self.request.destination, completeness))
    }

    fn read_file(&self, path: &Path) -> Result<String, Error> {
        fs::read_to_string(path).map_err(|e| workspace_error(path, e))
    }

    fn write_file(&self, name: &str, content: &str) -> Result<PathBuf, Error> {
        let path = self.folder.join(name);
        fs::write(&path, content).map_err(|e| workspace_error(&path, e))?;
        Ok(path)
    }
}

/// Nome só para leitura humana; a ordem do merge vem da lista de partes.
fn file_stem(part: &Part) -> String {
    match part.kind {
        PartKind::Opening => "parte-000-abertura".to_owned(),
        PartKind::Lesson { position } => format!("parte-{position:03}"),
    }
}

fn part_progress(part: &Part, total: usize) -> Progress {
    match part.kind {
        PartKind::Opening => Progress::Opening,
        PartKind::Lesson { position } => Progress::Lesson {
            position,
            total,
            title: part.title.clone().unwrap_or_default(),
        },
    }
}

#[cfg(test)]
#[path = "pipeline_tests.rs"]
mod tests;
