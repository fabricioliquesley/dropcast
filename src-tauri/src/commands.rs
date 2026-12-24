//! Comandos chamados pela UI. A webview não recebe acesso ao sistema de arquivos nem
//! escolhe caminhos para abrir: tudo sai do estado mantido no Rust.

use std::path::PathBuf;

use course_pdf::single_docx;
use tauri::{AppHandle, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::conversion::{self, session, update};
use crate::popover;
use crate::session::{Session, View};

type CommandResult = Result<(), String>;

#[tauri::command]
pub fn current_view(app: AppHandle) -> View {
    session(&app).view()
}

/// Recebe os caminhos soltos na gaveta; mais de um é rejeitado (CA-04).
///
/// `async` para rodar fora da thread principal: um drive de rede pode demorar.
#[tauri::command]
pub async fn select_paths(app: AppHandle, paths: Vec<PathBuf>) -> CommandResult {
    let file = single_docx(paths).map_err(|e| e.to_string())?;
    update(&app, |session| session.select(Some(file)))
}

/// Abre o diálogo nativo. Fechá-lo mantém o arquivo atual.
#[tauri::command]
pub async fn pick_file(app: AppHandle, window: WebviewWindow) -> CommandResult {
    // `blocking_*` não pode rodar na thread principal; comandos async rodam fora dela.
    // O parent faz o diálogo abrir acima da nossa janela "sempre no topo".
    let picked = window
        .dialog()
        .file()
        .set_title("Selecionar curso")
        .add_filter("Documento do Word", &["docx"])
        .set_parent(&window)
        .blocking_pick_file();
    match picked.and_then(|path| path.into_path().ok()) {
        Some(path) => select_paths(app, vec![path]).await,
        None => Ok(()),
    }
}

#[tauri::command]
pub fn clear_file(app: AppHandle) -> CommandResult {
    update(&app, |session| session.select(None))
}

#[tauri::command]
pub fn generate_pdf(app: AppHandle) {
    conversion::start(&app);
}

#[tauri::command]
pub fn cancel_conversion(app: AppHandle) {
    update(&app, Session::cancel);
}

#[tauri::command]
pub async fn open_pdf(app: AppHandle) -> CommandResult {
    let pdf = published_pdf(&app)?;
    let opened = app
        .opener()
        .open_path(pdf.to_string_lossy(), None::<String>);
    opened.map_err(|e| format!("Não foi possível abrir o PDF: {e}"))
}

#[tauri::command]
pub async fn open_folder(app: AppHandle) -> CommandResult {
    let pdf = published_pdf(&app)?;
    let opened = app.opener().reveal_item_in_dir(pdf);
    opened.map_err(|e| format!("Não foi possível abrir a pasta: {e}"))
}

fn published_pdf(app: &AppHandle) -> Result<PathBuf, String> {
    let output = session(app).output().map(PathBuf::from);
    output.ok_or_else(|| "Nenhum PDF foi gerado ainda.".to_owned())
}

/// Abre no Bloco de Notas: `.toml` não tem programa associado em um Windows limpo.
#[tauri::command]
pub async fn open_config(app: AppHandle) -> CommandResult {
    let config = conversion::config_file(&app).map_err(|e| e.to_string())?;
    let opened = app
        .opener()
        .open_path(config.to_string_lossy(), Some("notepad"));
    opened.map_err(|e| format!("Não foi possível abrir as configurações: {e}"))
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    popover::hide(&app);
}
