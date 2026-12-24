//! Critérios de aceite pela CLI, com Pandoc, Typst e `pdftotext` (Poppler) reais.
//!
//! Rodar: `cargo test -p course-pdf --test aceite -- --ignored`

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use lopdf::{Document, Object};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    folder.join(name).with_extension("docx")
}

struct Session {
    folder: TempDir,
}

impl Session {
    /// Pasta com espaço e acento, como é comum no Windows.
    fn new() -> Self {
        let folder = TempDir::with_prefix("saída do curso ").unwrap();
        Self { folder }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn convert(&self, source: &Path, options: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_course-pdf-cli"))
            .args(options)
            .arg(source)
            .arg(self.path("curso.pdf"))
            .output()
            .unwrap()
    }

    fn write_config(&self, text: &str) -> String {
        let path = self.path("config.toml");
        fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_owned()
    }

    /// Texto de cada página do PDF publicado, sem espaços nem quebras de linha.
    ///
    /// O Poppler serve também de leitor independente da biblioteca que fez o merge.
    fn pages(&self) -> Vec<String> {
        let pdf = self.path("curso.pdf");
        let output = Command::new("pdftotext").arg(pdf).arg("-").output();
        let text = String::from_utf8(output.unwrap().stdout).unwrap();
        let pages = text.split_terminator('\u{c}');
        pages
            .map(|page| page.split_whitespace().collect())
            .collect()
    }
}

fn assert_success(output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
}

fn image_count(pdf: &Document) -> usize {
    let is_image = |object: &&Object| {
        let stream = object.as_stream();
        stream
            .is_ok_and(|s| s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image"))
    };
    pdf.objects.values().filter(is_image).count()
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca01_reference_course_becomes_one_ordered_pdf() {
    let session = Session::new();
    assert_success(&session.convert(&fixture("referencia"), &[]));
    let pages = session.pages();
    assert_eq!(pages.len(), 4);
    assert!(pages[0].contains("Apresentaçãodocurso"), "{}", pages[0]);
    for (page, title) in pages[1..]
        .iter()
        .zip(["Lição01—Instalação", "Uso", "Exercícios"])
    {
        assert!(page.starts_with(title), "{page}");
    }
    assert!(pages[1].contains("Requisitos"));
    assert!(pages[2].contains("cargotest") && pages[2].contains("Testa"));
    let pdf = Document::load(session.path("curso.pdf")).unwrap();
    assert_eq!(image_count(&pdf), 2);
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca02_course_starting_with_a_lesson_has_no_opening() {
    let session = Session::new();
    assert_success(&session.convert(&fixture("sem-abertura"), &[]));
    let pages = session.pages();
    assert_eq!(pages.len(), 2);
    assert!(pages[0].starts_with("Primeira"));
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca03_document_without_lessons_publishes_nothing() {
    let session = Session::new();
    let output = session.convert(&fixture("sem-titulo-1"), &[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Título 1"));
    assert!(!session.path("curso.pdf").exists());
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn cover_cross_lesson_links_and_special_characters_survive() {
    let session = Session::new();
    let output = session.convert(&fixture("casos-reais"), &[]);
    assert_success(&output);
    let progress = String::from_utf8_lossy(&output.stderr);
    assert!(
        progress.contains("Abertura\nLição 1 de 2 — Lição A"),
        "{progress}"
    );
    let pages = session.pages();
    assert_eq!(pages.len(), 3, "o Título 1 vazio não pode virar lição");
    assert!(
        pages[0].starts_with("CursoCompletoMaterialdoaluno"),
        "{}",
        pages[0]
    );
    assert!(pages[0].contains("Váparaasegundalição"));
    assert!(pages[2].contains(r"#cerquilhaeC:\pasta"), "{}", pages[2]);
    assert!(pages[2].contains("@usuario<rotulo>"));
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn internal_link_points_to_a_page_of_the_final_pdf() {
    let session = Session::new();
    assert_success(&session.convert(&fixture("casos-reais"), &[]));
    let pdf = Document::load(session.path("curso.pdf")).unwrap();
    let lesson = pdf.get_pages()[&2];
    let links = pdf.get_page_annotations(lesson).unwrap();
    let target = links[0].get(b"Dest").unwrap();
    let target = pdf.dereference(target).unwrap().1.as_array().unwrap();
    assert_eq!(target[0].as_reference().unwrap(), lesson);
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca05_invalid_configuration_is_reported_before_converting() {
    let session = Session::new();
    let config = session.write_config("typst = '/nao/existe/typst'");
    let output = session.convert(&fixture("referencia"), &["--config", &config]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("`typst`"), "{stderr}");
    assert!(!stderr.contains("Lendo o documento"));
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca07_ca09_typst_failure_keeps_old_pdf_and_marks_intermediates() {
    let session = Session::new();
    fs::write(session.path("curso.pdf"), "antigo").unwrap();
    // Falha só na segunda lição, depois de a primeira ter sido compilada.
    let template = "#let parte(tipo: \"\", titulo: none, posicao: none, conteudo) = {\n\
                    if posicao == 2 { panic(\"defeito\") }\n conteudo }";
    fs::write(session.path("t.typ"), template).unwrap();
    let config = session.write_config(&format!(
        "reter_intermediarios = true\ntemplate = '{}'",
        session.path("t.typ").display()
    ));
    let options = ["--substituir", "--config", &config];
    let output = session.convert(&fixture("referencia"), &options);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Lição “Uso”"), "{stderr}");
    assert!(stderr.contains("defeito"), "{stderr}");
    assert!(!stderr.contains("Comandos principais"), "{stderr}");
    assert_eq!(fs::read(session.path("curso.pdf")).unwrap(), b"antigo");
    let retained = session.path("curso-intermediarios-001-incompleto");
    assert!(retained.join("parte-001.pdf").is_file());
    assert!(retained.join("media/image1.png").is_file());
    let markdown = fs::read_to_string(retained.join("curso.md")).unwrap();
    assert!(markdown.contains("Exercícios"));
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca11_existing_pdf_is_replaced_only_when_authorized() {
    let session = Session::new();
    fs::write(session.path("curso.pdf"), "antigo").unwrap();
    let refused = session.convert(&fixture("sem-abertura"), &[]);
    assert!(!refused.status.success());
    assert_eq!(fs::read(session.path("curso.pdf")).unwrap(), b"antigo");
    assert_success(&session.convert(&fixture("sem-abertura"), &["--substituir"]));
    assert_eq!(session.pages().len(), 2);
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca12_custom_template_applies_to_every_part() {
    let session = Session::new();
    let template = "#let parte(tipo: \"\", titulo: none, posicao: none, conteudo) = {\n\
                    [MARCA #tipo #posicao]\n conteudo }";
    fs::write(session.path("t.typ"), template).unwrap();
    let config = session.write_config(&format!("template = '{}'", session.path("t.typ").display()));
    assert_success(&session.convert(&fixture("referencia"), &["--config", &config]));
    let pages = session.pages();
    let marks = [
        "MARCAabertura",
        "MARCAlição1Lição01",
        "MARCAlição2Uso",
        "MARCAlição3Exercícios",
    ];
    for (page, mark) in pages.iter().zip(marks) {
        assert!(page.starts_with(mark), "{page}");
    }
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca12_example_template_keeps_titles_and_order() {
    let session = Session::new();
    let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../exemplos/template-ca12.typ");
    let config = session.write_config(&format!("template = '{}'", template.display()));
    assert_success(&session.convert(&fixture("referencia"), &["--config", &config]));
    let pages = session.pages();
    let starts = ["ABERTURA", "LIÇÃO1Lição01", "LIÇÃO2Uso", "LIÇÃO3Exercícios"];
    assert_eq!(pages.len(), starts.len());
    for (page, start) in pages.iter().zip(starts) {
        assert!(page.starts_with(start), "{page}");
    }
}

#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn malformed_docx_is_reported_as_a_reading_failure() {
    let session = Session::new();
    let broken = session.path("quebrado.docx");
    fs::write(&broken, "isto não é um docx").unwrap();
    let output = session.convert(&broken, &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Leitura do documento"), "{stderr}");
}

/// Cancela assim que a segunda lição começa a compilar.
#[test]
#[ignore = "exige Pandoc, Typst e pdftotext"]
fn ca08_cancelling_keeps_old_pdf_and_discards_intermediates() {
    use course_pdf::{
        convert, CancelToken, Error, LopdfMerger, Overwrite, Progress, Request, SearchFolders,
        Settings, Toolchain, Tools,
    };
    let session = Session::new();
    fs::write(session.path("curso.pdf"), "antigo").unwrap();
    let settings = Settings {
        keep_intermediates: true,
        ..Settings::default()
    };
    let cancel = CancelToken::default();
    let folders = SearchFolders::from_environment();
    let toolchain = Toolchain::locate(&settings, &folders, &cancel).unwrap();
    let request = Request {
        source: fixture("referencia"),
        destination: session.path("curso.pdf"),
        overwrite: Overwrite::Authorized,
    };
    let tools = Tools {
        converter: &toolchain.pandoc,
        typesetter: &toolchain.typst,
        merger: &LopdfMerger,
    };
    let cancel_at_second = |progress| {
        if matches!(progress, Progress::Lesson { position: 2, .. }) {
            cancel.cancel();
        }
    };
    let report = convert(&request, &settings, tools, &cancel, &cancel_at_second);
    assert!(matches!(report.outcome, Err(Error::Cancelled)));
    assert_eq!(fs::read(session.path("curso.pdf")).unwrap(), b"antigo");
    assert_eq!(fs::read_dir(session.folder.path()).unwrap().count(), 1);
}
