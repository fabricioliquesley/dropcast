//! Pipeline DOCX → PDF. Não depende de UI nem de Tauri.

mod ast;
mod cancel;
mod config;
mod deps;
mod error;
mod isolate;
mod merge;
mod pandoc;
mod process;
mod publish;
mod retention;
mod split;
mod typst_render;
#[cfg(test)]
mod test_support;
