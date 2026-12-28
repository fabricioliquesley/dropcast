//! Localização e verificação do Pandoc e do Typst (RF-03).

use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::cancel::CancelToken;
use crate::config::Settings;
use crate::error::{Error, Tool};
use crate::pandoc::Pandoc;
use crate::process::{Invocation, ProcessError};
use crate::typst_render::Typst;

const PROBE_TIMEOUT: Duration = Duration::from_secs(20);

/// Locais comuns de instalação no Windows: variável de ambiente e subpasta.
///
/// Um app aberto pela bandeja antes da instalação ainda tem o PATH antigo, então
/// procurar só no PATH não basta.
const WINDOWS_LOCATIONS: [(&str, &str); 7] = [
    ("LOCALAPPDATA", "Pandoc"),
    ("ProgramFiles", "Pandoc"),
    ("LOCALAPPDATA", "Microsoft/WinGet/Links"),
    ("ProgramFiles", "WinGet/Links"),
    ("USERPROFILE", "scoop/shims"),
    ("USERPROFILE", ".cargo/bin"),
    ("ProgramData", "chocolatey/bin"),
];

/// Pastas onde procurar executáveis, em ordem de preferência.
#[derive(Debug, Clone, Default)]
pub struct SearchFolders(pub Vec<PathBuf>);

impl SearchFolders {
    /// PATH do processo, seguido dos locais comuns do Windows.
    pub fn from_environment() -> Self {
        let path = env::var_os("PATH").unwrap_or_default();
        let common = WINDOWS_LOCATIONS.iter().filter_map(|(variable, folder)| {
            Some(PathBuf::from(env::var_os(variable)?).join(folder))
        });
        Self(env::split_paths(&path).chain(common).collect())
    }

    fn find(&self, tool: Tool) -> Option<PathBuf> {
        let file = format!("{}{}", tool.command_name(), env::consts::EXE_SUFFIX);
        let candidates = self.0.iter().filter(|folder| folder.is_absolute());
        candidates
            .map(|folder| folder.join(&file))
            .find(|path| path.is_file())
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
        folders: &SearchFolders,
        cancel: &CancelToken,
    ) -> Result<Self, Error> {
        Self::locate_with(settings, folders, &|program| ask_version(program, cancel))
    }

    fn locate_with(
        settings: &Settings,
        folders: &SearchFolders,
        probe: Probe<'_>,
    ) -> Result<Self, Error> {
        let timeout = settings.timeout;
        let locate = |tool| locate(tool, settings.explicit_path(tool), folders, probe);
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
    folders: &SearchFolders,
    probe: Probe<'_>,
) -> Result<PathBuf, Error> {
    let found = explicit
        .map(Path::to_path_buf)
        .or_else(|| folders.find(tool));
    let program = found.ok_or(Error::MissingTool { tool })?;
    match probe(&program) {
        Ok(()) => Ok(program),
        Err(ProcessError::Cancelled) => Err(Error::Cancelled),
        Err(failure) => Err(Error::UnusableTool { tool, failure }),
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

    fn locate_in(folder: &Path, settings: &Settings, probe: Probe<'_>) -> Result<Toolchain, Error> {
        let folders = SearchFolders(vec![folder.to_path_buf()]);
        Toolchain::locate_with(settings, &folders, probe)
    }

    #[test]
    fn missing_tool_is_named_with_its_field() {
        let folder = tempfile::tempdir().unwrap();
        install(folder.path(), "pandoc");
        let error = locate_in(folder.path(), &Settings::default(), &|_| Ok(())).unwrap_err();
        assert!(matches!(error, Error::MissingTool { tool: Tool::Typst }));
        assert!(error.to_string().contains("`typst` no config.toml"));
    }

    #[test]
    fn explicit_path_wins_over_detection() {
        let folder = tempfile::tempdir().unwrap();
        install(folder.path(), "pandoc");
        let typst = install(folder.path(), "typst");
        let custom = install(folder.path(), "outro pandoc");
        let settings = Settings {
            pandoc: Some(custom.clone()),
            ..Settings::default()
        };
        let toolchain = locate_in(folder.path(), &settings, &|_| Ok(())).unwrap();
        assert_eq!(toolchain.pandoc.program, custom);
        assert_eq!(toolchain.typst.program, typst);
    }

    #[test]
    fn tool_that_does_not_run_is_rejected() {
        let folder = tempfile::tempdir().unwrap();
        install(folder.path(), "pandoc");
        let broken = |_: &Path| {
            let stderr = "quebrado".to_owned();
            Err(ProcessError::Failed { stderr })
        };
        let error = locate_in(folder.path(), &Settings::default(), &broken).unwrap_err();
        assert!(matches!(
            error,
            Error::UnusableTool {
                tool: Tool::Pandoc,
                ..
            }
        ));
        assert!(error.details().contains("quebrado"));
    }
}
