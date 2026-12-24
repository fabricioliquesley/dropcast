use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DetectionSource {
    /// Assinatura (magic bytes) ou heurística de texto sobre o conteúdo.
    Content,
    /// Só pela extensão do nome.
    Extension,
    /// Nada reconhecido; caiu em `application/octet-stream`.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileType {
    /// Melhor palpite de MIME type.
    pub mime: String,
    pub source: DetectionSource,
    /// MIME sugerido pela extensão, quando existe.
    pub extension_mime: Option<String>,
    /// Conteúdo e extensão apontam para famílias diferentes (ex.: PNG salvo como .pdf).
    pub mismatch: bool,
}

const OCTET_STREAM: &str = "application/octet-stream";

/// Detecta o tipo a partir dos primeiros bytes do arquivo, usando a extensão como apoio.
///
/// O conteúdo tem prioridade porque extensões mentem; a extensão só decide quando
/// o conteúdo não tem assinatura conhecida (texto, JSON, CSV etc.).
pub fn detect_type(header: &[u8], path: &Path) -> FileType {
    let by_content = infer::get(header).map(|t| t.mime_type().to_owned());
    let by_extension = mime_guess::from_path(path)
        .first()
        .map(|m| m.essence_str().to_owned());

    match by_content {
        Some(mime) => {
            let mismatch = by_extension
                .as_deref()
                .is_some_and(|ext| top_level(ext) != top_level(&mime));
            FileType {
                mime,
                source: DetectionSource::Content,
                extension_mime: by_extension,
                mismatch,
            }
        }
        None => match by_extension {
            Some(ext) => FileType {
                mime: ext.clone(),
                source: DetectionSource::Extension,
                extension_mime: Some(ext),
                mismatch: false,
            },
            None if looks_like_text(header) => FileType {
                mime: "text/plain".to_owned(),
                source: DetectionSource::Content,
                extension_mime: None,
                mismatch: false,
            },
            None => FileType {
                mime: OCTET_STREAM.to_owned(),
                source: DetectionSource::Unknown,
                extension_mime: None,
                mismatch: false,
            },
        },
    }
}

/// Compara só a família ("image", "application"...), porque `infer` e `mime_guess`
/// às vezes divergem no subtipo do mesmo formato (ex.: `audio/m4a` vs `audio/mp4`).
fn top_level(mime: &str) -> &str {
    mime.split('/').next().unwrap_or(mime)
}

/// Texto = UTF-8 válido sem bytes NUL. Um caractere multibyte cortado no fim do
/// buffer de amostra não conta como inválido.
fn looks_like_text(header: &[u8]) -> bool {
    if header.is_empty() || header.contains(&0) {
        return false;
    }
    match std::str::from_utf8(header) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    const PDF: &[u8] = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n";

    fn detect(header: &[u8], name: &str) -> FileType {
        detect_type(header, Path::new(name))
    }

    #[test]
    fn magic_bytes_win() {
        let t = detect(PNG, "foto.png");
        assert_eq!(t.mime, "image/png");
        assert_eq!(t.source, DetectionSource::Content);
        assert!(!t.mismatch);

        assert_eq!(detect(PDF, "relatorio.pdf").mime, "application/pdf");
    }

    #[test]
    fn content_is_detected_without_extension() {
        let t = detect(PNG, "sem_extensao");
        assert_eq!(t.mime, "image/png");
        assert_eq!(t.extension_mime, None);
    }

    #[test]
    fn flags_extension_mismatch() {
        let t = detect(PNG, "contrato.pdf");
        assert_eq!(t.mime, "image/png");
        assert_eq!(t.extension_mime.as_deref(), Some("application/pdf"));
        assert!(t.mismatch);
    }

    #[test]
    fn falls_back_to_extension_for_plain_text_formats() {
        let t = detect(b"{\"ok\": true}", "dados.json");
        assert_eq!(t.mime, "application/json");
        assert_eq!(t.source, DetectionSource::Extension);

        assert_eq!(detect(b"a,b\n1,2\n", "planilha.csv").mime, "text/csv");
    }

    #[test]
    fn extension_is_case_insensitive() {
        assert_eq!(detect(b"ola", "NOTAS.TXT").mime, "text/plain");
    }

    #[test]
    fn text_heuristic_without_extension() {
        let t = detect("Olá, mundo!\n".as_bytes(), "LEIAME");
        assert_eq!(t.mime, "text/plain");
        assert_eq!(t.source, DetectionSource::Content);
    }

    #[test]
    fn utf8_cut_at_buffer_end_is_still_text() {
        // "é" = C3 A9; a amostra terminou no meio do caractere.
        assert!(looks_like_text(b"caf\xc3"));
        assert!(!looks_like_text(b"caf\xc3(")); // sequência inválida no meio
    }

    #[test]
    fn binary_without_extension_is_unknown() {
        let t = detect(&[0x00, 0x13, 0x37, 0xfe, 0x00], "blob");
        assert_eq!(t.mime, OCTET_STREAM);
        assert_eq!(t.source, DetectionSource::Unknown);
    }

    #[test]
    fn empty_file_uses_extension_or_unknown() {
        assert_eq!(detect(b"", "vazio.txt").mime, "text/plain");
        assert_eq!(detect(b"", "vazio").source, DetectionSource::Unknown);
    }
}
