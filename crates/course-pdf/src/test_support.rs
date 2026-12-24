//! Fakes e PDFs mínimos para testes que não exigem Pandoc nem Typst.

use std::cell::Cell;
use std::fs;
use std::path::Path;

use lopdf::{dictionary, Document, Object};

use crate::cancel::CancelToken;
use crate::pandoc::{DocumentConverter, OutputFormat};
use crate::process::ProcessError;
use crate::typst_render::Typesetter;

/// PDF com uma página por largura; a largura identifica a página nos testes.
///
/// O `MediaBox` fica no nó pai quando há uma só página, para cobrir a herança.
pub fn write_pdf(path: &Path, widths: &[i64]) {
    let mut pdf = Document::with_version("1.7");
    let tree = pdf.new_object_id();
    let media_box =
        |width: i64| -> Object { vec![0.into(), 0.into(), width.into(), 50.into()].into() };
    let kids: Vec<Object> = widths
        .iter()
        .map(|width| {
            let mut page = dictionary! { "Type" => "Page", "Parent" => tree };
            if widths.len() > 1 {
                page.set("MediaBox", media_box(*width));
            }
            pdf.add_object(page).into()
        })
        .collect();
    let mut node =
        dictionary! { "Type" => "Pages", "Count" => widths.len() as i64, "Kids" => kids };
    if let [width] = widths {
        node.set("MediaBox", media_box(*width));
    }
    pdf.objects.insert(tree, node.into());
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    pdf.trailer.set("Root", catalog);
    pdf.save(path).unwrap();
}

pub fn page_widths(path: &Path) -> Vec<i64> {
    let pdf = Document::load(path).unwrap();
    let width = |id| {
        let page = pdf.get_dictionary(id).unwrap();
        page.get(b"MediaBox").unwrap().as_array().unwrap()[2]
            .as_i64()
            .unwrap()
    };
    pdf.get_pages().into_values().map(width).collect()
}

/// Devolve sempre o mesmo AST e, ao escrever, copia o AST recebido.
pub struct FakePandoc {
    pub ast: String,
}

impl DocumentConverter for FakePandoc {
    fn read_docx(&self, _: &Path, ast: &Path, _: &CancelToken) -> Result<(), ProcessError> {
        fs::write(ast, &self.ast).unwrap();
        Ok(())
    }

    fn write(
        &self,
        ast: &Path,
        _: OutputFormat,
        output: &Path,
        _: &CancelToken,
    ) -> Result<(), ProcessError> {
        fs::copy(ast, output).unwrap();
        Ok(())
    }
}

/// Gera PDFs de uma página com larguras 101, 102… na ordem das chamadas.
#[derive(Default)]
pub struct FakeTypst {
    pub calls: Cell<i64>,
    /// Falha na chamada de número indicado.
    pub fail_on: Option<i64>,
    /// Cancela durante a chamada de número indicado.
    pub cancel_on: Option<i64>,
}

impl Typesetter for FakeTypst {
    fn compile(&self, _: &Path, pdf: &Path, cancel: &CancelToken) -> Result<(), ProcessError> {
        let call = self.calls.get() + 1;
        self.calls.set(call);
        if self.fail_on == Some(call) {
            let stderr = "erro: motivo técnico".to_owned();
            return Err(ProcessError::Failed { stderr });
        }
        if self.cancel_on == Some(call) {
            cancel.cancel();
            return Err(ProcessError::Cancelled);
        }
        write_pdf(pdf, &[100 + call]);
        Ok(())
    }
}
