//! Leitura e validação do `config.toml` (RF-02).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use toml::{Table, Value};

use crate::error::{Error, Stage, Tool};
use crate::typst_render::DEFAULT_TEMPLATE;

/// Conteúdo gravado quando o `config.toml` ainda não existe.
pub const DEFAULT_CONFIG: &str = include_str!("../assets/config.toml");

const TEMPLATE: &str = "template";
const KEEP: &str = "reter_intermediarios";
const TIMEOUT: &str = "tempo_limite_segundos";
const FIELDS: [&str; 5] = [TEMPLATE, KEEP, "pandoc", "typst", TIMEOUT];
const DEFAULT_TIMEOUT: i64 = 300;
const MAX_TIMEOUT: i64 = 24 * 60 * 60;

/// Configuração congelada de uma execução (CA-10).
///
/// Guarda o texto do template, e não o caminho: editar o arquivo durante a
/// conversão não pode afetar as partes que faltam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub template: String,
    pub keep_intermediates: bool,
    /// Caminhos explícitos; `None` usa a ferramenta incluída.
    pub pandoc: Option<PathBuf>,
    pub typst: Option<PathBuf>,
    /// Limite de cada chamada ao Pandoc ou ao Typst.
    pub timeout: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            template: DEFAULT_TEMPLATE.to_owned(),
            keep_intermediates: false,
            pandoc: None,
            typst: None,
            timeout: Duration::from_secs(DEFAULT_TIMEOUT as u64),
        }
    }
}

impl Settings {
    /// Lê e valida o arquivo.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = fs::read_to_string(path).map_err(|e| io_error("ler", path, e))?;
        Self::parse(&text)
    }

    pub fn explicit_path(&self, tool: Tool) -> Option<&Path> {
        match tool {
            Tool::Pandoc => self.pandoc.as_deref(),
            Tool::Typst => self.typst.as_deref(),
        }
    }

    fn parse(text: &str) -> Result<Self, Error> {
        // O Bloco de Notas pode gravar um BOM no início do arquivo.
        let text = text.trim_start_matches('\u{feff}');
        let table: Table = text
            .parse()
            .map_err(|e: toml::de::Error| Error::MalformedConfig {
                detail: e.to_string(),
            })?;
        reject_unknown_fields(&table)?;
        Ok(Self {
            template: read_template(&table)?,
            keep_intermediates: read_bool(&table, KEEP)?,
            pandoc: read_file_path(&table, "pandoc")?,
            typst: read_file_path(&table, "typst")?,
            timeout: read_timeout(&table)?,
        })
    }
}

/// Cria o arquivo com os valores iniciais se ele não existir. Nunca sobrescreve.
pub fn ensure_exists(path: &Path) -> Result<(), Error> {
    let folder = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder).map_err(|e| io_error("criar", folder, e))?;
    let created = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| io::Write::write_all(&mut file, DEFAULT_CONFIG.as_bytes()));
    match created {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => Err(io_error("criar", path, e)),
        _ => Ok(()),
    }
}

fn io_error(action: &'static str, path: &Path, source: io::Error) -> Error {
    Error::Io {
        stage: Stage::Configuration,
        action,
        path: path.to_path_buf(),
        source,
    }
}

fn invalid(field: &str, value: impl ToString, expected: &str) -> Error {
    Error::InvalidConfig {
        field: field.to_owned(),
        value: value.to_string(),
        expected: expected.to_owned(),
    }
}

fn reject_unknown_fields(table: &Table) -> Result<(), Error> {
    match table
        .iter()
        .find(|(key, _)| !FIELDS.contains(&key.as_str()))
    {
        Some((key, value)) => {
            let expected = format!("um destes campos: {}", FIELDS.join(", "));
            Err(invalid(key, value, &expected))
        }
        None => Ok(()),
    }
}

fn read_bool(table: &Table, field: &str) -> Result<bool, Error> {
    match table.get(field) {
        None => Ok(false),
        Some(Value::Boolean(value)) => Ok(*value),
        Some(other) => Err(invalid(field, other, "true ou false")),
    }
}

/// Texto vazio equivale a campo ausente.
fn read_file_path(table: &Table, field: &str) -> Result<Option<PathBuf>, Error> {
    const EXPECTED: &str = "o caminho completo de um arquivo existente, entre aspas simples";
    let path = match table.get(field) {
        None => return Ok(None),
        Some(Value::String(text)) if text.trim().is_empty() => return Ok(None),
        Some(Value::String(text)) => PathBuf::from(text.trim()),
        Some(other) => return Err(invalid(field, other, EXPECTED)),
    };
    if !path.is_absolute() || !path.is_file() {
        return Err(invalid(field, path.display(), EXPECTED));
    }
    Ok(Some(path))
}

fn read_template(table: &Table) -> Result<String, Error> {
    let Some(path) = read_file_path(table, TEMPLATE)? else {
        return Ok(DEFAULT_TEMPLATE.to_owned());
    };
    fs::read_to_string(&path).map_err(|_| {
        invalid(
            TEMPLATE,
            path.display(),
            "um arquivo .typ legível, em UTF-8",
        )
    })
}

fn read_timeout(table: &Table) -> Result<Duration, Error> {
    let seconds = match table.get(TIMEOUT) {
        None => DEFAULT_TIMEOUT,
        Some(Value::Integer(seconds)) if (1..=MAX_TIMEOUT).contains(seconds) => *seconds,
        Some(other) => {
            let expected = format!("um número inteiro de 1 a {MAX_TIMEOUT}");
            return Err(invalid(TIMEOUT, other, &expected));
        }
    };
    Ok(Duration::from_secs(seconds.unsigned_abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid_field(text: &str) -> String {
        match Settings::parse(text) {
            Err(Error::InvalidConfig { field, .. }) => field,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn initial_file_and_empty_file_mean_the_defaults() {
        assert_eq!(
            Settings::parse(DEFAULT_CONFIG).unwrap(),
            Settings::default()
        );
        assert_eq!(Settings::parse("").unwrap(), Settings::default());
        assert_eq!(
            Settings::parse("\u{feff}pandoc = ''").unwrap(),
            Settings::default()
        );
    }

    /// Quem atualiza mantém o arquivo antigo (CA-15).
    #[test]
    fn config_created_by_the_mvp_is_still_valid() {
        let text = "template = ''\nreter_intermediarios = false\npandoc = ''\n\
                    typst = ''\ntempo_limite_segundos = 300\n";
        assert_eq!(Settings::parse(text).unwrap(), Settings::default());
    }

    #[test]
    fn each_invalid_value_names_its_field() {
        assert_eq!(invalid_field("reter_intermediarios = 'sim'"), KEEP);
        assert_eq!(invalid_field("tempo_limite_segundos = 0"), TIMEOUT);
        assert_eq!(invalid_field("pandoc = 3"), "pandoc");
        assert_eq!(invalid_field("typst = '/nao/existe'"), "typst");
        assert_eq!(invalid_field("template = 'relativo.typ'"), TEMPLATE);
        assert_eq!(invalid_field("pandok = ''"), "pandok");
    }

    #[test]
    fn broken_toml_points_to_the_line() {
        let error = Settings::parse("pandoc = 'a\n").unwrap_err();
        assert!(error.details().contains("line 1"), "{}", error.details());
    }

    #[test]
    fn template_is_frozen_when_loaded() {
        let folder = tempfile::tempdir().unwrap();
        let template = folder.path().join("meu.typ");
        let config = folder.path().join("config.toml");
        fs::write(&template, "antes").unwrap();
        fs::write(&config, format!("template = '{}'", template.display())).unwrap();
        let settings = Settings::load(&config).unwrap();
        fs::write(&template, "depois").unwrap();
        assert_eq!(settings.template, "antes");
        assert_eq!(Settings::load(&config).unwrap().template, "depois");
    }

    #[test]
    fn existing_config_is_never_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("nova pasta").join("config.toml");
        ensure_exists(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
        fs::write(&path, "typst = ''").unwrap();
        ensure_exists(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "typst = ''");
    }
}
