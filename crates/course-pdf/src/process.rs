//! Execução de processos externos com timeout e cancelamento.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::cancel::CancelToken;

const POLL_INTERVAL: Duration = Duration::from_millis(25);
/// Espera pelo fim do stderr depois que o processo sai. É limitada porque um
/// neto do processo (ex.: shim do Scoop) pode manter o pipe aberto.
const STDERR_GRACE: Duration = Duration::from_secs(2);
const STDERR_LIMIT: usize = 16 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("não pôde ser iniciado.")]
    NotStarted(#[source] std::io::Error),
    #[error("terminou com erro.")]
    Failed { stderr: String },
    #[error("passou do tempo limite de {} s (campo `tempo_limite_segundos`).", .limit.as_secs())]
    TimedOut { limit: Duration },
    #[error("foi cancelado.")]
    Cancelled,
}

impl ProcessError {
    pub fn details(&self) -> String {
        match self {
            ProcessError::NotStarted(source) => source.to_string(),
            ProcessError::Failed { stderr } => stderr.clone(),
            ProcessError::TimedOut { .. } | ProcessError::Cancelled => String::new(),
        }
    }
}

/// Uma chamada a um programa externo.
#[derive(Debug)]
pub(crate) struct Invocation<'a> {
    pub program: &'a Path,
    pub args: Vec<OsString>,
    pub folder: PathBuf,
    pub timeout: Duration,
}

impl Invocation<'_> {
    /// Executa até o fim, matando o processo no timeout ou no cancelamento.
    pub fn run(self, cancel: &CancelToken) -> Result<(), ProcessError> {
        if cancel.is_cancelled() {
            return Err(ProcessError::Cancelled);
        }
        let mut child = self.spawn().map_err(ProcessError::NotStarted)?;
        let stderr = collect_stderr(&mut child);
        let waited = wait(&mut child, self.timeout, cancel);
        if waited.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if waited? {
            return Ok(());
        }
        let stderr = stderr.recv_timeout(STDERR_GRACE).unwrap_or_default();
        Err(ProcessError::Failed { stderr })
    }

    fn spawn(&self) -> std::io::Result<Child> {
        let mut command = Command::new(self.program);
        command
            .args(&self.args)
            .current_dir(&self.folder)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        hide_console(&mut command);
        command.spawn()
    }
}

/// `Ok(true)` se o processo terminou com sucesso.
fn wait(child: &mut Child, limit: Duration, cancel: &CancelToken) -> Result<bool, ProcessError> {
    let deadline = Instant::now() + limit;
    loop {
        if let Some(status) = child.try_wait().map_err(ProcessError::NotStarted)? {
            return Ok(status.success());
        }
        if cancel.is_cancelled() {
            return Err(ProcessError::Cancelled);
        }
        if Instant::now() >= deadline {
            return Err(ProcessError::TimedOut { limit });
        }
        thread::sleep(POLL_INTERVAL);
    }
}

/// Lê em outra thread: um stderr cheio bloquearia o processo filho.
fn collect_stderr(child: &mut Child) -> Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    if let Some(mut pipe) = child.stderr.take() {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            bytes.truncate(STDERR_LIMIT);
            let _ = sender.send(String::from_utf8_lossy(&bytes).trim().to_owned());
        });
    }
    receiver
}

/// Sem isto, cada Pandoc/Typst piscaria uma janela de console sobre o app.
#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    fn invocation(program: &'static str, args: &[&str], timeout: Duration) -> Invocation<'static> {
        Invocation {
            program: Path::new(program),
            args: args.iter().map(Into::into).collect(),
            folder: std::env::temp_dir(),
            timeout,
        }
    }

    /// Escreve `motivo` no stderr e termina com erro.
    fn failing() -> Invocation<'static> {
        if cfg!(windows) {
            invocation("cmd", &["/C", "echo motivo>&2& exit 3"], LONG)
        } else {
            invocation("/bin/sh", &["-c", "echo motivo >&2; exit 3"], LONG)
        }
    }

    /// Dura uns 30 s se ninguém o matar.
    fn sleeping(timeout: Duration) -> Invocation<'static> {
        if cfg!(windows) {
            invocation("ping", &["-n", "30", "127.0.0.1"], timeout)
        } else {
            invocation("/bin/sleep", &["30"], timeout)
        }
    }

    #[test]
    fn failure_carries_stderr() {
        let result = failing().run(&CancelToken::default());
        assert!(matches!(result, Err(ProcessError::Failed { stderr }) if stderr == "motivo"));
    }

    #[cfg(unix)]
    #[test]
    fn large_stderr_does_not_block_and_is_truncated() {
        let script = "head -c 300000 /dev/zero | tr '\\0' x >&2; exit 1";
        let result = invocation("/bin/sh", &["-c", script], LONG).run(&CancelToken::default());
        let Err(ProcessError::Failed { stderr }) = result else {
            panic!("{result:?}");
        };
        assert_eq!(stderr.len(), STDERR_LIMIT);
    }

    #[test]
    fn timeout_kills_the_process() {
        let started = Instant::now();
        let result = sleeping(Duration::from_millis(100)).run(&CancelToken::default());
        assert!(matches!(result, Err(ProcessError::TimedOut { .. })));
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn cancelling_kills_the_running_process() {
        let cancel = CancelToken::default();
        let remote = cancel.clone();
        let started = Instant::now();
        let canceller = thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            remote.cancel();
        });
        let result = sleeping(LONG).run(&cancel);
        canceller.join().unwrap();
        assert!(matches!(result, Err(ProcessError::Cancelled)));
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn missing_program_is_reported() {
        let result = invocation("/nao/existe", &[], LONG).run(&CancelToken::default());
        assert!(matches!(result, Err(ProcessError::NotStarted(_))));
    }
}
