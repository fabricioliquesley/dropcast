//! Publicação atômica do PDF consolidado (RF-09).

use std::fs::File;
use std::io;
use std::path::Path;

use crate::cancel::CancelToken;
use crate::error::{Error, Stage};

/// O que o usuário autorizou para um destino que já existe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overwrite {
    Forbidden,
    Authorized,
}

/// Copia `merged` para um temporário ao lado do destino e o renomeia no fim.
///
/// O temporário é apagado em qualquer falha, e um PDF preexistente só muda no
/// renomeio final.
pub fn publish(
    merged: &Path,
    destination: &Path,
    overwrite: Overwrite,
    cancel: &CancelToken,
) -> Result<(), Error> {
    let failed = |action, source| Error::Io {
        stage: Stage::Publishing,
        action,
        path: destination.to_path_buf(),
        source,
    };
    if overwrite == Overwrite::Forbidden && destination.exists() {
        return Err(exists(destination));
    }
    let folder = destination.parent().unwrap_or(Path::new("."));
    let stem = destination.file_stem().unwrap_or_default();
    let mut staged = tempfile::Builder::new()
        .prefix(stem)
        .suffix(".pdf.tmp")
        .tempfile_in(folder)
        .map_err(|e| failed("gravar", e))?;
    File::open(merged)
        .and_then(|mut source| io::copy(&mut source, &mut staged))
        .and_then(|_| staged.as_file().sync_all())
        .map_err(|e| failed("gravar", e))?;
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let persisted = match overwrite {
        Overwrite::Authorized => staged.persist(destination),
        // Recusa atômica: cobre um arquivo criado depois da checagem acima.
        Overwrite::Forbidden => staged.persist_noclobber(destination),
    };
    match persisted {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => Err(exists(destination)),
        // No Windows, a causa mais comum é o PDF estar aberto em um leitor.
        Err(e) => Err(failed(
            "substituir (ele está aberto em outro programa?)",
            e.error,
        )),
    }
}

fn exists(destination: &Path) -> Error {
    Error::DestinationExists {
        path: destination.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn folder_with(files: &[(&str, &str)]) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (name, content) in files {
            fs::write(folder.path().join(name), content).unwrap();
        }
        folder
    }

    fn names(folder: &TempDir) -> Vec<String> {
        let entries = fs::read_dir(folder.path()).unwrap();
        let mut names: Vec<String> = entries
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn publish_in(
        folder: &TempDir,
        overwrite: Overwrite,
        cancel: &CancelToken,
    ) -> Result<(), Error> {
        let path = |name| folder.path().join(name);
        publish(&path("novo"), &path("curso.pdf"), overwrite, cancel)
    }

    #[test]
    fn authorized_overwrite_replaces_and_leaves_no_temporary() {
        let folder = folder_with(&[("novo", "novo"), ("curso.pdf", "antigo")]);
        publish_in(&folder, Overwrite::Authorized, &CancelToken::default()).unwrap();
        let content = fs::read_to_string(folder.path().join("curso.pdf")).unwrap();
        assert_eq!(content, "novo");
        assert_eq!(names(&folder), ["curso.pdf", "novo"]);
    }

    #[test]
    fn unauthorized_overwrite_preserves_the_existing_pdf() {
        let folder = folder_with(&[("novo", "novo"), ("curso.pdf", "antigo")]);
        let result = publish_in(&folder, Overwrite::Forbidden, &CancelToken::default());
        assert!(matches!(result, Err(Error::DestinationExists { .. })));
        let content = fs::read_to_string(folder.path().join("curso.pdf")).unwrap();
        assert_eq!(content, "antigo");
    }

    #[test]
    fn cancelling_before_the_rename_publishes_nothing() {
        let folder = folder_with(&[("novo", "novo")]);
        let cancel = CancelToken::default();
        cancel.cancel();
        let result = publish_in(&folder, Overwrite::Forbidden, &cancel);
        assert!(matches!(result, Err(Error::Cancelled)));
        assert_eq!(names(&folder), ["novo"]);
    }
}
