//! Validação do que o usuário selecionou ou arrastou (RF-01).

use std::path::PathBuf;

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
