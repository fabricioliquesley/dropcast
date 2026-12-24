//! Arquivo de entrada e nome do PDF de saída (RF-01, PRD §2).

use std::path::{Path, PathBuf};

use crate::error::Error;

/// Aceita exatamente um `.docx` existente; um grupo é rejeitado inteiro (CA-04).
///
/// ```
/// let error = course_pdf::single_docx(vec!["a.docx".into(), "b.docx".into()]).unwrap_err();
/// assert!(error.to_string().contains("um .docx por vez"));
/// ```
pub fn single_docx(mut paths: Vec<PathBuf>) -> Result<PathBuf, Error> {
    let reject = |message: &str| Err(Error::InvalidInput(message.to_owned()));
    let path = match (paths.pop(), paths.is_empty()) {
        (Some(path), true) => path,
        (None, _) => return reject("Nenhum arquivo foi selecionado."),
        (Some(_), false) => {
            return reject("O app aceita um .docx por vez. Nenhum dos arquivos foi selecionado.")
        }
    };
    let extension = path.extension().unwrap_or_default();
    if !extension.eq_ignore_ascii_case("docx") {
        return reject("O arquivo precisa ser um documento do Word no formato .docx.");
    }
    if !path.is_file() {
        return reject("O arquivo selecionado não existe mais ou não pode ser lido.");
    }
    Ok(path)
}

/// Destino sugerido: mesma pasta e nome-base do documento, com extensão `.pdf`.
///
/// ```
/// let pdf = course_pdf::suggested_pdf("cursos/rust.v2.docx".as_ref());
/// assert_eq!(pdf, std::path::Path::new("cursos/rust.v2.pdf"));
/// ```
pub fn suggested_pdf(source: &Path) -> PathBuf {
    source.with_extension("pdf")
}

/// Acrescenta `.pdf` ao nome digitado sem trocar o que o usuário escreveu.
///
/// ```
/// let pdf = course_pdf::with_pdf_extension("curso v1.2".into());
/// assert_eq!(pdf, std::path::Path::new("curso v1.2.pdf"));
/// ```
pub fn with_pdf_extension(path: PathBuf) -> PathBuf {
    let extension = path.extension().unwrap_or_default();
    if extension.eq_ignore_ascii_case("pdf") {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".pdf");
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn accepts_one_docx_in_any_letter_case() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Lição.DOCX");
        fs::write(&path, "").unwrap();
        assert_eq!(single_docx(vec![path.clone()]).unwrap(), path);
    }

    #[test]
    fn rejects_nothing_other_types_and_missing_files() {
        for paths in [
            vec![],
            vec!["a.pdf".into()],
            vec!["/nao/existe.docx".into()],
        ] {
            assert!(matches!(single_docx(paths), Err(Error::InvalidInput(_))));
        }
    }
}
