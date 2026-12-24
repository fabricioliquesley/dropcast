//! A janela "gaveta": criação, posicionamento e mostrar/esconder.

use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

pub const LABEL: &str = "main";
/// Avisa a UI para tocar a animação de entrada.
const SHOWN_EVENT: &str = "popover-shown";

const WIDTH: f64 = 360.0;
const HEIGHT: f64 = 480.0;
/// Distância das bordas da área útil da tela, em pixels lógicos.
const MARGIN: f64 = 12.0;

pub fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Conversor de Cursos")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        // Janela opaca com sombra do DWM; o Windows 11 arredonda os cantos sozinho.
        .shadow(true)
        .build()
}

pub fn toggle(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide(app);
    } else {
        show(app, anchor);
    }
}

/// Mostra a janela. `anchor` é a posição do clique no ícone da bandeja, quando conhecida.
pub fn show(app: &AppHandle, anchor: Option<PhysicalPosition<f64>>) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if let Err(err) = reveal(&window, anchor) {
        eprintln!("conversor-cursos: não foi possível mostrar a janela: {err}");
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if let Err(err) = window.hide() {
            eprintln!("conversor-cursos: não foi possível esconder a janela: {err}");
        }
    }
}

fn reveal(window: &WebviewWindow, anchor: Option<PhysicalPosition<f64>>) -> tauri::Result<()> {
    place(window, anchor)?;
    window.show()?;
    window.unminimize()?;
    window.set_focus()?;
    window.emit(SHOWN_EVENT, ())?;
    Ok(())
}

/// Posiciona perto da bandeja, em coordenadas de tela.
fn place(window: &WebviewWindow, anchor: Option<PhysicalPosition<f64>>) -> tauri::Result<()> {
    let monitor = match anchor {
        Some(p) => window.monitor_from_point(p.x, p.y)?,
        None => None,
    };
    let monitor = match monitor {
        Some(m) => Some(m),
        None => window.primary_monitor()?,
    };
    let Some(monitor) = monitor else {
        return Ok(());
    };

    // Tamanho calculado a partir das constantes, sem depender de `outer_size()`.
    let scale = monitor.scale_factor();
    let (w, h) = (
        (WIDTH * scale).round() as i32,
        (HEIGHT * scale).round() as i32,
    );
    let margin = (MARGIN * scale).round() as i32;

    // Área útil = tela menos barra de tarefas/painéis.
    let area = monitor.work_area();
    let left = area.position.x;
    let top = area.position.y;
    let right = left + area.size.width as i32;
    let bottom = top + area.size.height as i32;

    let (x, y) = match anchor {
        // Centraliza no ícone e abre para dentro da tela: acima se a barra está embaixo.
        Some(p) => {
            let near_bottom = p.y as i32 > (top + bottom) / 2;
            let y = if near_bottom {
                bottom - h - margin
            } else {
                top + margin
            };
            (p.x as i32 - w / 2, y)
        }
        // Sem âncora (menu "Abrir", 2ª instância): canto inferior direito, onde fica a bandeja.
        None => (right - w - margin, bottom - h - margin),
    };

    // min/max em vez de clamp: clamp entra em pânico se a tela for menor que a janela.
    let x = x.min(right - w - margin).max(left + margin);
    let y = y.min(bottom - h - margin).max(top + margin);
    window.set_position(PhysicalPosition::new(x, y))
}
