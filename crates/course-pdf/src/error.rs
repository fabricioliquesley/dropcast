//! Erros do pipeline: etapa, parte do curso (quando houver) e detalhe técnico (RF-13).

use std::fmt;
use std::path::PathBuf;

use crate::process::ProcessError;

/// Etapa da conversão em que um erro aconteceu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Input,
    Configuration,
    Dependencies,
    Conversion,
    Splitting,
    Rendering,
    Merging,
    Publishing,
    Retention,
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stage::Input => "Seleção do arquivo",
            Stage::Configuration => "Configuração",
            Stage::Dependencies => "Verificação das ferramentas",
            Stage::Conversion => "Leitura do documento",
            Stage::Splitting => "Divisão em lições",
            Stage::Rendering => "Compilação",
            Stage::Merging => "Consolidação do PDF",
            Stage::Publishing => "Publicação do PDF",
            Stage::Retention => "Retenção de intermediários",
        })
    }
}

/// Ferramenta externa usada pelo pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pandoc,
    Typst,
}

impl Tool {
    /// Nome do executável e também do campo correspondente no `config.toml`.
    pub fn command_name(self) -> &'static str {
        match self {
            Tool::Pandoc => "pandoc",
            Tool::Typst => "typst",
        }
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Tool::Pandoc => "Pandoc",
            Tool::Typst => "Typst",
        })
    }
}

/// De onde veio o executável, que decide como o usuário corrige uma falha (RF-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolOrigin {
    /// Caminho informado no `config.toml`.
    Config,
    /// Incluído na instalação do Dropcast.
    Bundled,
    /// Encontrado no `PATH`; só em desenvolvimento e na CLI.
    SystemPath,
}

impl ToolOrigin {
    fn advice(self, tool: Tool) -> String {
        let field = tool.command_name();
        match self {
            Self::Config => format!("Verifique o campo `{field}` no config.toml."),
            Self::Bundled => "Reinstale o Dropcast para corrigir.".to_owned(),
            Self::SystemPath => {
                format!("Instale-o no PATH ou informe o caminho em `{field}` no config.toml.")
            }
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    InvalidInput(String),

    #[error("Campo `{field}` inválido no config.toml: recebido {value}; esperado {expected}.")]
    InvalidConfig {
        field: String,
        value: String,
        expected: String,
    },

    #[error("O config.toml não é um TOML válido.")]
    MalformedConfig { detail: String },

    #[error("{tool} não foi encontrado. {}", .origin.advice(*.tool))]
    MissingTool { tool: Tool, origin: ToolOrigin },

    #[error("{tool} não pôde ser executado. {}", .origin.advice(*.tool))]
    UnusableTool {
        tool: Tool,
        origin: ToolOrigin,
        failure: ProcessError,
    },

    #[error(
        "Nenhuma lição encontrada. No Word, aplique o estilo “Título 1” ao título de cada lição \
         (guia Página Inicial › Estilos) e tente de novo. Negrito ou letra maior não contam."
    )]
    NoLessons,

    #[error("{}", tool_message(*.tool, .part.as_deref(), .failure))]
    ToolFailed {
        tool: Tool,
        stage: Stage,
        /// Rótulo da parte, como `Lição “Uso”` ou `Abertura`.
        part: Option<String>,
        failure: ProcessError,
    },

    #[error("O Pandoc devolveu um documento em formato inesperado.")]
    MalformedDocument { detail: String },

    #[error("Não foi possível reunir os PDFs das partes.")]
    Merge { detail: String },

    #[error("Já existe um arquivo em {}. Ele não foi alterado.", .path.display())]
    DestinationExists { path: PathBuf },

    #[error("Não foi possível {action} {}.", .path.display())]
    Io {
        stage: Stage,
        action: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("Conversão cancelada.")]
    Cancelled,
}

fn tool_message(tool: Tool, part: Option<&str>, failure: &ProcessError) -> String {
    match part {
        Some(part) => format!("{part}: {tool} {failure}"),
        None => format!("{tool} {failure}"),
    }
}

impl Error {
    /// Associa a falha de um processo à etapa; cancelamento nunca vira falha.
    pub(crate) fn from_process(
        tool: Tool,
        stage: Stage,
        part: Option<String>,
        failure: ProcessError,
    ) -> Self {
        match failure {
            ProcessError::Cancelled => Error::Cancelled,
            failure => Error::ToolFailed {
                tool,
                stage,
                part,
                failure,
            },
        }
    }

    pub fn stage(&self) -> Option<Stage> {
        Some(match self {
            Error::InvalidInput(_) => Stage::Input,
            Error::InvalidConfig { .. } | Error::MalformedConfig { .. } => Stage::Configuration,
            Error::MissingTool { .. } | Error::UnusableTool { .. } => Stage::Dependencies,
            Error::NoLessons => Stage::Splitting,
            Error::MalformedDocument { .. } => Stage::Conversion,
            Error::Merge { .. } => Stage::Merging,
            Error::DestinationExists { .. } => Stage::Publishing,
            Error::ToolFailed { stage, .. } | Error::Io { stage, .. } => *stage,
            Error::Cancelled => return None,
        })
    }

    /// Texto técnico para cópia. Nunca inclui o conteúdo do curso (RF-13).
    pub fn details(&self) -> String {
        let stage = self.stage().map(|stage| format!("Etapa: {stage}\n"));
        let technical = match self {
            Error::MalformedConfig { detail }
            | Error::MalformedDocument { detail }
            | Error::Merge { detail } => detail.clone(),
            Error::ToolFailed { failure, .. } | Error::UnusableTool { failure, .. } => {
                failure.details()
            }
            Error::Io { source, .. } => source.to_string(),
            _ => String::new(),
        };
        let text = format!("{}{self}\n\n{technical}", stage.unwrap_or_default());
        text.trim_end().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_bring_stage_part_and_stderr() {
        let error = Error::from_process(
            Tool::Typst,
            Stage::Rendering,
            Some("Lição “Uso”".into()),
            ProcessError::Failed {
                stderr: "erro: x".into(),
            },
        );
        let details = error.details();
        for expected in ["Compilação", "Lição “Uso”", "Typst", "erro: x"] {
            assert!(details.contains(expected), "{details}");
        }
    }

    #[test]
    fn cancelled_process_is_not_a_tool_failure() {
        let error =
            Error::from_process(Tool::Typst, Stage::Rendering, None, ProcessError::Cancelled);
        assert!(matches!(error, Error::Cancelled));
    }
}
