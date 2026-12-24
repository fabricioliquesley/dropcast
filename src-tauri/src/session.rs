//! Estado da gaveta. É a única fonte da verdade: a UI só desenha o que recebe daqui,
//! e por isso reabrir a janela mostra a situação atual (RF-10, CA-06).

use std::path::{Path, PathBuf};

use course_pdf::{CancelToken, Error, Report};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileLabel {
    name: String,
    folder: String,
}

impl FileLabel {
    fn new(path: &Path) -> Self {
        let text = |part: Option<&std::ffi::OsStr>| {
            part.map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        Self {
            name: text(path.file_name()),
            folder: text(path.parent().map(Path::as_os_str)),
        }
    }
}

/// O que a UI mostra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Phase {
    /// Sem execução; a UI oferece seleção ou “Gerar PDF”.
    Ready,
    Running {
        step: String,
        cancelling: bool,
    },
    Done {
        output: FileLabel,
        notice: Option<String>,
    },
    Failed {
        stage: String,
        message: String,
        details: String,
        notice: Option<String>,
    },
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    file: Option<FileLabel>,
    #[serde(flatten)]
    phase: Phase,
}

/// Dados de uma execução recém-iniciada.
#[derive(Debug)]
pub struct Job {
    pub source: PathBuf,
    pub cancel: CancelToken,
}

#[derive(Debug)]
pub struct Session {
    file: Option<PathBuf>,
    output: Option<PathBuf>,
    phase: Phase,
    cancel: CancelToken,
    quit_when_finished: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            file: None,
            output: None,
            phase: Phase::Ready,
            cancel: CancelToken::default(),
            quit_when_finished: false,
        }
    }
}

impl Session {
    pub fn view(&self) -> View {
        View {
            file: self.file.as_deref().map(FileLabel::new),
            phase: self.phase.clone(),
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.phase, Phase::Running { .. })
    }

    /// PDF publicado pela última execução, se ela teve sucesso.
    pub fn output(&self) -> Option<&Path> {
        self.output.as_deref()
    }

    pub fn select(&mut self, file: Option<PathBuf>) -> Result<(), String> {
        if self.is_busy() {
            return Err("Aguarde a conversão atual terminar ou cancele-a.".into());
        }
        self.file = file;
        self.output = None;
        self.phase = Phase::Ready;
        Ok(())
    }

    /// Reserva a execução única. Devolve `None` se já houver uma ou faltar o arquivo.
    pub fn start(&mut self) -> Option<Job> {
        if self.is_busy() {
            return None;
        }
        let source = self.file.clone()?;
        self.output = None;
        self.cancel = CancelToken::default();
        self.set_step("Verificando configuração e ferramentas".into());
        let cancel = self.cancel.clone();
        Some(Job { source, cancel })
    }

    pub fn set_step(&mut self, step: String) {
        let cancelling = self.cancel.is_cancelled();
        self.phase = Phase::Running { step, cancelling };
    }

    pub fn cancel(&mut self) {
        if let Phase::Running { cancelling, .. } = &mut self.phase {
            *cancelling = true;
            self.cancel.cancel();
        }
    }

    /// Pede para sair: `true` se o app já pode fechar; senão, cancela e fecha no fim.
    pub fn request_quit(&mut self) -> bool {
        self.quit_when_finished = self.is_busy();
        self.cancel();
        !self.quit_when_finished
    }

    /// Volta ao arquivo selecionado, como quando o usuário fecha o “Salvar como”.
    pub fn abandon(&mut self) -> bool {
        self.phase = Phase::Ready;
        self.quit_when_finished
    }

    /// Registra o resultado; `true` se o app deve fechar em seguida.
    pub fn finish(&mut self, destination: PathBuf, report: Report) -> bool {
        let notice = report.retained.map(|retained| match retained {
            Ok(folder) => format!("Intermediários em {}", FileLabel::new(&folder).name),
            Err(error) => error.to_string(),
        });
        match report.outcome {
            Ok(()) => {
                let output = FileLabel::new(&destination);
                self.output = Some(destination);
                self.phase = Phase::Done { output, notice };
            }
            Err(error) => self.set_failure(error, notice),
        }
        self.quit_when_finished
    }

    /// Registra uma falha anterior à conversão, como configuração inválida.
    pub fn fail(&mut self, error: Error) -> bool {
        self.set_failure(error, None);
        self.quit_when_finished
    }

    fn set_failure(&mut self, error: Error, notice: Option<String>) {
        self.phase = match error.stage() {
            None => Phase::Cancelled,
            Some(stage) => Phase::Failed {
                stage: stage.to_string(),
                message: error.to_string(),
                details: error.details(),
                notice,
            },
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> (Session, Job) {
        let mut session = Session::default();
        session.select(Some("pasta/curso.docx".into())).unwrap();
        let job = session.start().unwrap();
        (session, job)
    }

    fn report(outcome: Result<(), Error>) -> Report {
        Report {
            outcome,
            retained: None,
        }
    }

    #[test]
    fn only_one_conversion_runs_and_the_file_is_locked() {
        let (mut session, _job) = running();
        assert!(session.start().is_none());
        assert!(session.select(None).is_err());
        assert_eq!(session.view().file.unwrap().name, "curso.docx");
    }

    #[test]
    fn nothing_starts_without_a_file() {
        assert!(Session::default().start().is_none());
    }

    #[test]
    fn cancelling_signals_the_job_and_survives_a_late_step() {
        let (mut session, job) = running();
        session.cancel();
        session.set_step("Lição 2 de 3 — Uso".into());
        assert!(job.cancel.is_cancelled());
        assert!(matches!(
            session.phase,
            Phase::Running {
                cancelling: true,
                ..
            }
        ));
        session.finish("x.pdf".into(), report(Err(Error::Cancelled)));
        assert_eq!(session.phase, Phase::Cancelled);
        assert!(!session.start().unwrap().cancel.is_cancelled());
    }

    #[test]
    fn output_can_be_opened_only_after_success() {
        let (mut session, _job) = running();
        session.finish("x.pdf".into(), report(Err(Error::NoLessons)));
        assert!(session.output().is_none());
        session.start().unwrap();
        session.finish("x.pdf".into(), report(Ok(())));
        assert_eq!(session.output(), Some(Path::new("x.pdf")));
    }

    #[test]
    fn quitting_while_busy_cancels_and_waits_for_the_end() {
        assert!(Session::default().request_quit());
        let (mut session, job) = running();
        assert!(!session.request_quit());
        assert!(job.cancel.is_cancelled());
        assert!(session.finish("x.pdf".into(), report(Err(Error::Cancelled))));
    }
}
