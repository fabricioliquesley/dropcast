//! Pipeline DOCX → PDF. Não depende de UI nem de Tauri.
//!
//! O ponto de entrada é [`convert`], com as ferramentas de [`Toolchain::locate`] e a
//! configuração de [`Settings::load`].

mod ast;
mod cancel;
mod config;
mod deps;
mod error;
mod intake;
mod isolate;
mod merge;
mod pandoc;
mod pipeline;
mod process;
mod publish;
mod retention;
mod split;
#[cfg(test)]
mod test_support;
mod typst_render;

pub use cancel::CancelToken;
pub use config::{ensure_exists as ensure_config_exists, Settings, DEFAULT_CONFIG};
pub use deps::{ToolSource, Toolchain};
pub use error::{Error, Stage, Tool, ToolOrigin};
pub use intake::{single_docx, suggested_pdf, with_pdf_extension};
pub use merge::{LopdfMerger, PdfMerger};
pub use pandoc::{DocumentConverter, OutputFormat, Pandoc};
pub use pipeline::{convert, Progress, Report, Request, Tools};
pub use process::ProcessError;
pub use publish::Overwrite;
pub use typst_render::{Typesetter, Typst, DEFAULT_TEMPLATE};
