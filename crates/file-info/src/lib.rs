//! Metadados de arquivos para o File Peek.
//!
//! Nunca carrega o arquivo inteiro: usa `fs::metadata` e lê no máximo
//! [`SNIFF_LEN`] bytes do início para detectar o tipo pelo conteúdo.

mod detect;
mod size;

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Local};
use serde::{Serialize, Serializer};
use thiserror::Error;

pub use detect::{detect_type, DetectionSource, FileType};
pub use size::{format_bytes_exact, format_size, SizeUnits};

/// Quantos bytes do início do arquivo são lidos para detectar o tipo.
/// 8 KiB cobre todas as assinaturas conhecidas pelo `infer`.
pub const SNIFF_LEN: u64 = 8 * 1024;

#[derive(Debug, Error)]
pub enum FileInfoError {
    #[error("Arquivo não encontrado: {0}")]
    NotFound(PathBuf),
    #[error("Sem permissão para ler: {0}")]
    PermissionDenied(PathBuf),
    #[error("Isto é uma pasta, não um arquivo: {0}")]
    IsDirectory(PathBuf),
    #[error("Não é um arquivo comum (dispositivo, socket ou pipe): {0}")]
    NotRegularFile(PathBuf),
    #[error("Erro ao ler {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl FileInfoError {
    fn from_io(path: &Path, source: io::Error) -> Self {
        let path = path.to_path_buf();
        match source.kind() {
            io::ErrorKind::NotFound => Self::NotFound(path),
            io::ErrorKind::PermissionDenied => Self::PermissionDenied(path),
            _ => Self::Io { path, source },
        }
    }
}

// A UI só precisa da mensagem pronta; serializar como string mantém o contrato simples.
impl Serialize for FileInfoError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub name: String,
    pub extension: Option<String>,
    pub path: String,
    pub size_bytes: u64,
    /// Ex.: "1,5 MB"
    pub size_human: String,
    /// Ex.: "1.536.000 bytes"
    pub size_exact: String,
    pub file_type: FileType,
    /// Data/hora local de modificação, ex.: "19/12/2026 14:32".
    pub modified: Option<String>,
}

/// Lê os metadados de `path` sem carregar o conteúdo do arquivo.
pub fn inspect(path: &Path, units: SizeUnits) -> Result<FileInfo, FileInfoError> {
    let meta = fs::metadata(path).map_err(|e| FileInfoError::from_io(path, e))?;

    if meta.is_dir() {
        return Err(FileInfoError::IsDirectory(path.to_path_buf()));
    }
    // Abrir um FIFO bloquearia até alguém escrever nele.
    if !meta.is_file() {
        return Err(FileInfoError::NotRegularFile(path.to_path_buf()));
    }

    let header = read_header(path)?;
    let size = meta.len();

    Ok(FileInfo {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned()),
        extension: path.extension().map(|e| e.to_string_lossy().to_lowercase()),
        path: path.to_string_lossy().into_owned(),
        size_bytes: size,
        size_human: format_size(size, units),
        size_exact: format_bytes_exact(size),
        file_type: detect_type(&header, path),
        modified: meta.modified().ok().map(format_timestamp),
    })
}

fn read_header(path: &Path) -> Result<Vec<u8>, FileInfoError> {
    let file = File::open(path).map_err(|e| FileInfoError::from_io(path, e))?;
    let mut buf = Vec::with_capacity(SNIFF_LEN as usize);
    file.take(SNIFF_LEN)
        .read_to_end(&mut buf)
        .map_err(|e| FileInfoError::from_io(path, e))?;
    Ok(buf)
}

fn format_timestamp(time: SystemTime) -> String {
    DateTime::<Local>::from(time)
        .format("%d/%m/%Y %H:%M")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    #[test]
    fn inspects_regular_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("Foto.PNG");
        let mut f = File::create(&path).expect("create");
        f.write_all(PNG_MAGIC).expect("write");
        f.write_all(&vec![0u8; 2048]).expect("write");
        drop(f);

        let info = inspect(&path, SizeUnits::Binary).expect("inspect");
        assert_eq!(info.name, "Foto.PNG");
        assert_eq!(info.extension.as_deref(), Some("png"));
        assert_eq!(info.size_bytes, 2048 + PNG_MAGIC.len() as u64);
        assert_eq!(info.file_type.mime, "image/png");
        assert!(info.modified.is_some());
    }

    #[test]
    fn reads_at_most_sniff_len_bytes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("grande.bin");
        fs::write(&path, vec![7u8; (SNIFF_LEN * 4) as usize]).expect("write");

        assert_eq!(read_header(&path).expect("header").len() as u64, SNIFF_LEN);
        // O tamanho vem dos metadados, não do que foi lido.
        let info = inspect(&path, SizeUnits::Decimal).expect("inspect");
        assert_eq!(info.size_bytes, SNIFF_LEN * 4);
    }

    #[test]
    fn rejects_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = inspect(dir.path(), SizeUnits::Decimal).unwrap_err();
        assert!(matches!(err, FileInfoError::IsDirectory(_)));
    }

    #[test]
    fn reports_missing_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = inspect(&dir.path().join("nao-existe.txt"), SizeUnits::Decimal).unwrap_err();
        assert!(matches!(err, FileInfoError::NotFound(_)));
    }
}
