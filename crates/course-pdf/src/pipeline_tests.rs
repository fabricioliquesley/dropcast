//! Regras do pipeline com fakes; os CAs com ferramentas reais estão em `tests/`.

use std::cell::RefCell;

use serde_json::json;

use super::*;
use crate::merge::LopdfMerger;
use crate::test_support::{page_widths, FakePandoc, FakeTypst};

/// Abertura e duas lições, com numeração enganosa nos títulos.
fn course() -> FakePandoc {
    let heading = |text| json!({"t": "Header", "c": [1, ["", [], []], [{"t": "Str", "c": text}]]});
    let paragraph = json!({"t": "Para", "c": [{"t": "Str", "c": "conteúdo-sigiloso"}]});
    let blocks = [paragraph.clone(), heading("9"), paragraph, heading("Uso")];
    FakePandoc {
        ast: json!({"pandoc-api-version": [1, 23], "meta": {}, "blocks": blocks}).to_string(),
    }
}

struct Scenario {
    folder: TempDir,
    pandoc: FakePandoc,
    typst: FakeTypst,
    settings: Settings,
    progress: RefCell<Vec<String>>,
}

impl Scenario {
    /// Destino já existente, com o conteúdo `antigo`.
    fn new(typst: FakeTypst, keep_intermediates: bool) -> Self {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("curso.pdf"), "antigo").unwrap();
        Self {
            folder,
            pandoc: course(),
            typst,
            settings: Settings {
                keep_intermediates,
                ..Settings::default()
            },
            progress: RefCell::default(),
        }
    }

    fn destination(&self) -> PathBuf {
        self.folder.path().join("curso.pdf")
    }

    fn run(&self) -> Report {
        let request = Request {
            source: "curso.docx".into(),
            destination: self.destination(),
            overwrite: Overwrite::Authorized,
        };
        let tools = Tools {
            converter: &self.pandoc,
            typesetter: &self.typst,
            merger: &LopdfMerger,
        };
        let record = |progress: Progress| self.progress.borrow_mut().push(progress.to_string());
        convert(
            &request,
            &self.settings,
            tools,
            &CancelToken::default(),
            &record,
        )
    }

    fn assert_old_pdf_is_alone(&self) {
        assert_eq!(fs::read_to_string(self.destination()).unwrap(), "antigo");
        assert_eq!(fs::read_dir(self.folder.path()).unwrap().count(), 1);
    }
}

#[test]
fn publishes_opening_then_lessons_and_reports_progress() {
    let scenario = Scenario::new(FakeTypst::default(), false);
    let report = scenario.run();
    report.outcome.unwrap();
    assert!(report.retained.is_none());
    assert_eq!(page_widths(&scenario.destination()), [101, 102, 103]);
    let expected = [
        "Lendo o documento",
        "Abertura",
        "Lição 1 de 2 — 9",
        "Lição 2 de 2 — Uso",
        "Reunindo as partes",
        "Salvando o PDF",
    ];
    assert_eq!(*scenario.progress.borrow(), expected);
}

#[test]
fn failure_in_a_lesson_preserves_the_old_pdf_and_names_it() {
    let typst = FakeTypst {
        fail_on: Some(3),
        ..FakeTypst::default()
    };
    let scenario = Scenario::new(typst, false);
    let error = scenario.run().outcome.unwrap_err();
    assert_eq!(error.stage(), Some(Stage::Rendering));
    assert!(error.to_string().contains("Lição “Uso”"));
    assert!(error.details().contains("motivo técnico"));
    assert!(!error.details().contains("conteúdo-sigiloso"));
    scenario.assert_old_pdf_is_alone();
}

#[test]
fn cancelling_preserves_the_old_pdf_and_discards_intermediates() {
    let typst = FakeTypst {
        cancel_on: Some(2),
        ..FakeTypst::default()
    };
    let scenario = Scenario::new(typst, true);
    let report = scenario.run();
    assert!(matches!(report.outcome, Err(Error::Cancelled)));
    assert!(report.retained.is_none());
    scenario.assert_old_pdf_is_alone();
}

#[test]
fn retention_separates_successful_and_failed_runs() {
    let mut scenario = Scenario::new(FakeTypst::default(), true);
    let complete = scenario.run().retained.unwrap().unwrap();
    scenario.typst = FakeTypst {
        fail_on: Some(2),
        ..FakeTypst::default()
    };
    let incomplete = scenario.run().retained.unwrap().unwrap();

    assert!(incomplete.ends_with("curso-intermediarios-002-incompleto"));
    for file in [
        "curso.md",
        "parte-000-abertura.md",
        "parte-002.typ",
        "parte-002.pdf",
    ] {
        assert!(complete.join(file).is_file(), "{file}");
    }
    assert!(!incomplete.join("parte-001.pdf").exists());
}

#[test]
fn document_without_lessons_compiles_nothing() {
    let mut scenario = Scenario::new(FakeTypst::default(), false);
    scenario.pandoc.ast = r#"{"pandoc-api-version":[1],"meta":{},"blocks":[]}"#.into();
    let error = scenario.run().outcome.unwrap_err();
    assert!(matches!(error, Error::NoLessons));
    assert_eq!(scenario.typst.calls.get(), 0);
    scenario.assert_old_pdf_is_alone();
}

/// Documento com capa (estilo Título do Word) e os blocos dados.
fn with_cover(blocks: serde_json::Value) -> FakePandoc {
    let title = json!({"t": "MetaInlines", "c": [{"t": "Str", "c": "Capa"}]});
    let ast = json!({"pandoc-api-version": [1, 23], "meta": {"title": title}, "blocks": blocks});
    FakePandoc {
        ast: ast.to_string(),
    }
}

#[test]
fn cover_belongs_to_the_opening_and_is_not_a_lesson() {
    let mut scenario = Scenario::new(FakeTypst::default(), false);
    let lesson = json!({"t": "Header", "c": [1, ["", [], []], [{"t": "Str", "c": "Uso"}]]});
    scenario.pandoc = with_cover(json!([lesson]));
    scenario.run().outcome.unwrap();
    let progress = scenario.progress.borrow();
    assert_eq!(progress[1..3], ["Abertura", "Lição 1 de 1 — Uso"]);
}

#[test]
fn cover_alone_does_not_count_as_a_lesson() {
    let mut scenario = Scenario::new(FakeTypst::default(), false);
    scenario.pandoc = with_cover(json!([]));
    assert!(matches!(scenario.run().outcome, Err(Error::NoLessons)));
}
