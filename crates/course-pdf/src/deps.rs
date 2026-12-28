//! Localização e verificação do Pandoc e do Typst (RF-03).

use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::config::Settings;
use crate::error::{Error, Tool, ToolOrigin};
use crate::pandoc::Pandoc;
use crate::process::{Invocation, ProcessError};
use crate::typst_render::Typst;

const PROBE_TIMEOUT: Duration = Duration::from_secs(20);

/// Onde procurar uma ferramenta sem caminho explícito no `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolSource {
    /// Pasta das ferramentas incluídas no instalador (RF-14).
    Bundled(PathBuf),
    /// Pastas do `PATH`, para desenvolvimento e para a CLI.
    SystemPath(Vec<PathBuf>),
}

impl ToolSource {
    /// Usa o `PATH` do processo.
    pub fn system_path() -> Self {
        let path = env::var_os("PATH").unwrap_or_default();
        Self::SystemPath(env::split_paths(&path).collect())
    }

    fn origin(&self) -> ToolOrigin {
        match self {
            Self::Bundled(_) => ToolOrigin::Bundled,
            Self::SystemPath(_) => ToolOrigin::SystemPath,
        }
    }

    fn folders(&self) -> &[PathBuf] {
        match self {
            Self::Bundled(folder) => std::slice::from_ref(folder),
            Self::SystemPath(folders) => folders,
        }
    }

    /// Nunca recorre a outra origem: a versão usada mudaria sem aviso (RF-03).
    fn find(&self, tool: Tool) -> Result<PathBuf, Error> {
        let file = format!("{}{}", tool.command_name(), env::consts::EXE_SUFFIX);
        let origin = self.origin();
        self.folders()
            .iter()
            .filter(|folder| folder.is_absolute())
            .map(|folder| folder.join(&file))
            .find(|path| path.is_file())
            .ok_or(Error::MissingTool { tool, origin })
    }
}

/// Ferramentas externas verificadas e prontas para uso.
#[derive(Debug, Clone)]
pub struct Toolchain {
    pub pandoc: Pandoc,
    pub typst: Typst,
}

/// Confirma que um executável funciona.
type Probe<'a> = &'a dyn Fn(&Path) -> Result<(), ProcessError>;

impl Toolchain {
    /// Localiza as duas ferramentas e confirma que executam.
    pub fn locate(
        settings: &Settings,
        source: &ToolSource,
        cancel: &CancelToken,
    ) -> Result<Self, Error> {
        Self::locate_with(settings, source, &|program| ask_version(program, cancel))
    }

    fn locate_with(
        settings: &Settings,
        source: &ToolSource,
        probe: Probe<'_>,
    ) -> Result<Self, Error> {
        let timeout = settings.timeout;
        let locate = |tool| locate(tool, settings.explicit_path(tool), source, probe);
        let program = locate(Tool::Pandoc)?;
        let pandoc = Pandoc { program, timeout };
        let program = locate(Tool::Typst)?;
        let typst = Typst { program, timeout };
        Ok(Self { pandoc, typst })
    }
}

fn locate(
    tool: Tool,
    explicit: Option<&Path>,
    source: &ToolSource,
    probe: Probe<'_>,
) -> Result<PathBuf, Error> {
    let (program, origin) = match explicit {
        Some(path) => (path.to_path_buf(), ToolOrigin::Config),
        None => (source.find(tool)?, source.origin()),
    };
    match probe(&program) {
        Ok(()) => Ok(program),
        Err(ProcessError::Cancelled) => Err(Error::Cancelled),
        Err(failure) => Err(Error::UnusableTool {
            tool,
            origin,
            failure,
        }),
    }
}

fn ask_version(program: &Path, cancel: &CancelToken) -> Result<(), ProcessError> {
    let probe = Invocation {
        program,
        args: vec!["--version".into()],
        folder: env::temp_dir(),
        timeout: PROBE_TIMEOUT,
    };
    probe.run(cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn install(folder: &Path, name: &str) -> PathBuf {
        let path = folder.join(format!("{name}{}", env::consts::EXE_SUFFIX));
        fs::write(&path, "").unwrap();
        path
    }

    fn locate_bundled(
        folder: &Path,
        settings: &Settings,
        probe: Probe<'_>,
    ) -> Result<Toolchain, Error> {
        let source = ToolSource::Bundled(folder.to_path_buf());
        Toolchain::locate_with(settings, &source, probe)
    }

    fn broken(_: &Path) -> Result<(), ProcessError> {
        let stderr = "quebrado".to_owned();
        Err(ProcessError::Failed { stderr })
    }

    #[test]
    fn bundled_tools_are_used_without_configuration() {
        let folder = tempfile::tempdir().unwrap();
        let pandoc = install(folder.path(), "pandoc");
        let typst = install(folder.path(), "typst");
        let toolchain = locate_bundled(folder.path(), &Settings::default(), &|_| Ok(())).unwrap();
        assert_eq!(toolchain.pandoc.program, pandoc);
        assert_eq!(toolchain.typst.program, typst);
    }

    #[test]
    fn missing_bundled_tool_asks_to_reinstall() {
        let folder = tempfile::tempdir().unwrap();
        install(folder.path(), "pandoc");
        let error = locate_bundled(folder.path(), &Settings::default(), &|_| Ok(())).unwrap_err();
        assert!(matches!(
            error,
            Error::MissingTool {
                tool: Tool::Typst,
                origin: ToolOrigin::Bundled
            }
        ));
        let message = error.to_string();
        assert!(message.contains("Typst") && message.contains("Reinstale"));
        assert!(!message.contains("config.toml"), "{message}");
    }

    #[test]
    fn tool_missing_from_path_is_named_with_its_field() {
        let source = ToolSource::SystemPath(Vec::new());
        let error = Toolchain::locate_with(&Settings::default(), &source, &|_| Ok(())).unwrap_err();
        assert!(error.to_string().contains("`pandoc` no config.toml"));
    }

    #[test]
    fn explicit_path_wins_over_the_bundled_tool() {
        let folder = tempfile::tempdir().unwrap();
        install(folder.path(), "pandoc");
        let typst = install(folder.path(), "typst");
        let custom = install(folder.path(), "outro pandoc");
        let settings = Settings {
            pandoc: Some(custom.clone()),
            ..Settings::default()
        };
        let toolchain = locate_bundled(folder.path(), &settings, &|_| Ok(())).unwrap();
        assert_eq!(toolchain.pandoc.program, custom);
        assert_eq!(toolchain.typst.program, typst);
    }

    #[test]
    fn broken_bundled_tool_asks_to_reinstall() {
        let folder = tempfile::tempdir().unwrap();
        install(folder.path(), "pandoc");
        let error = locate_bundled(folder.path(), &Settings::default(), &broken).unwrap_err();
        assert!(error.to_string().contains("Reinstale"), "{error}");
        assert!(error.details().contains("quebrado"));
    }

    #[test]
    fn broken_explicit_tool_points_to_its_field() {
        let folder = tempfile::tempdir().unwrap();
        let settings = Settings {
            pandoc: Some(install(folder.path(), "pandoc")),
            ..Settings::default()
        };
        let error = locate_bundled(folder.path(), &settings, &broken).unwrap_err();
        assert!(error.to_string().contains("campo `pandoc`"), "{error}");
        assert!(!error.to_string().contains("Reinstale"), "{error}");
    }
}
