//! Comandos chamados pela UI. Toda leitura de disco fica aqui no Rust:
//! a webview não recebe nenhuma permissão de sistema de arquivos.

use std::path::PathBuf;

use file_info::{FileInfo, FileInfoError, SizeUnits};
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

use crate::popover;

/// `async` para rodar fora da thread principal: `metadata` num drive de rede pode demorar.
#[tauri::command]
pub async fn inspect_path(path: PathBuf) -> Result<FileInfo, FileInfoError> {
    file_info::inspect(&path, SizeUnits::Binary)
}

/// Abre o diálogo nativo. Devolve `None` se o usuário cancelar.
#[tauri::command]
pub async fn pick_file(window: WebviewWindow) -> Result<Option<FileInfo>, FileInfoError> {
    // `blocking_*` não pode rodar na thread principal; comandos async rodam fora dela.
    // O parent faz o diálogo abrir acima da nossa janela "sempre no topo".
    let picked = window
        .dialog()
        .file()
        .set_title("Selecionar arquivo")
        .set_parent(&window)
        .blocking_pick_file();

    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    file_info::inspect(&path, SizeUnits::Binary).map(Some)
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    popover::hide(&app);
}
