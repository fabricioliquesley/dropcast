//! Cópia dos intermediários para uma pasta própria da execução (RF-12).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, Stage};

const INCOMPLETE_SUFFIX: &str = "-incompleto";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Completeness {
    Complete,
    Incomplete,
}

/// Copia `workspace` para `<nome>-intermediarios-NNN` ao lado do destino.
pub(crate) fn retain(
    workspace: &Path,
    destination: &Path,
    completeness: Completeness,
) -> Result<PathBuf, Error> {
    let failed = |path: &Path, source| Error::Io {
        stage: Stage::Retention,
        action: "guardar os intermediários em",
        path: path.to_path_buf(),
        source,
    };
    let folder = create_unique_folder(destination, completeness)
        .map_err(|e| failed(destination.parent().unwrap_or(destination), e))?;
    copy_tree(workspace, &folder).map_err(|e| failed(&folder, e))?;
    Ok(folder)
}

fn create_unique_folder(destination: &Path, completeness: Completeness) -> io::Result<PathBuf> {
    let parent = destination.parent().unwrap_or(Path::new("."));
    let stem = destination
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let suffix = match completeness {
        Completeness::Complete => "",
        Completeness::Incomplete => INCOMPLETE_SUFFIX,
    };
    for run in 1_u32.. {
        let name = format!("{stem}-intermediarios-{run:03}");
        let variants = [name.clone(), format!("{name}{INCOMPLETE_SUFFIX}")];
        if variants.iter().any(|name| parent.join(name).exists()) {
            continue;
        }
        let folder = parent.join(format!("{name}{suffix}"));
        // `create_dir` falha se a pasta surgir entre a checagem e a criação.
        match fs::create_dir(&folder) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            result => return result.map(|()| folder),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&target)?;
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_run_gets_its_own_folder_and_failures_are_marked() {
        let output = tempfile::tempdir().unwrap();
        let workspace = tempfile::tempdir().unwrap();
        fs::create_dir(workspace.path().join("media")).unwrap();
        fs::write(workspace.path().join("media/a.png"), "x").unwrap();
        let destination = output.path().join("curso.pdf");
        let run = |completeness| retain(workspace.path(), &destination, completeness).unwrap();

        let first = run(Completeness::Complete);
        let second = run(Completeness::Incomplete);
        let third = run(Completeness::Complete);

        assert!(first.ends_with("curso-intermediarios-001"));
        assert!(second.ends_with("curso-intermediarios-002-incompleto"));
        assert!(third.ends_with("curso-intermediarios-003"));
        assert!(second.join("media/a.png").is_file());
    }
}
