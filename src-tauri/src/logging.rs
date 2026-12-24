//! Log de depuração em JSON. Nunca recebe títulos, caminhos ou conteúdo do curso.

use std::fs::{self, File};
use std::io;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

/// Grava em `app.log`, recomeçado a cada abertura do app. Sem log, o app segue.
pub fn start(app: &AppHandle) {
    match create_file(app) {
        Ok(file) => {
            let subscriber = tracing_subscriber::fmt().json();
            let _ = subscriber.with_writer(Mutex::new(file)).try_init();
        }
        Err(error) => eprintln!("conversor-cursos: sem arquivo de log: {error}"),
    }
}

fn create_file(app: &AppHandle) -> io::Result<File> {
    let folder = app.path().app_log_dir().map_err(io::Error::other)?;
    fs::create_dir_all(&folder)?;
    File::create(folder.join("app.log"))
}
