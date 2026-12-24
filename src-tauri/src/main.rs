// Em release, não abre um console junto com o app no Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod popover;
mod tray;

use tauri::WindowEvent;

fn main() {
    // O app vive na bandeja; `--show` abre o popover já na inicialização.
    let show_on_start = std::env::args().any(|a| a == "--show");

    let result = tauri::Builder::default()
        // Precisa ser o primeiro plugin: uma segunda execução só reabre a janela existente.
        // Abrir o app de novo pelo menu Iniciar com ele já rodando mostra o popover.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            popover::show(app, None);
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::inspect_path,
            commands::pick_file,
            commands::hide_window,
        ])
        .setup(move |app| {
            popover::create(app.handle())?;
            tray::create(app.handle())?;
            if show_on_start {
                popover::show(app.handle(), None);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Alt+F4 esconde em vez de destruir a janela; só "Sair" encerra o app.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!());

    if let Err(err) = result {
        eprintln!("file-peek: falha ao executar: {err}");
        std::process::exit(1);
    }
}
