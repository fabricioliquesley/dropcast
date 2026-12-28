//! Liga a gaveta ao pipeline: diálogos, thread de fundo e eventos.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use course_pdf::{
    convert, ensure_config_exists, suggested_pdf, with_pdf_extension, Error, LopdfMerger,
    Overwrite, Progress, Request, Settings, Stage, ToolSource, Toolchain, Tools,
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::popover;
use crate::session::{Job, Session};

/// Leva a `View` atual para a UI a cada mudança.
const VIEW_EVENT: &str = "view-changed";

/// Pasta das ferramentas incluídas, dentro dos recursos do app (RF-14).
const BUNDLED_TOOLS: &str = "ferramentas";

#[derive(Default)]
pub struct SharedSession(Mutex<Session>);

/// Um pânico em outra thread não deve travar a gaveta: o estado continua legível.
pub fn session(app: &AppHandle) -> MutexGuard<'_, Session> {
    let shared = app.state::<SharedSession>().inner();
    shared.0.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Altera o estado e avisa a UI, sem segurar o lock durante o envio.
pub fn update<T>(app: &AppHandle, change: impl FnOnce(&mut Session) -> T) -> T {
    let (result, view) = {
        let mut session = session(app);
        (change(&mut session), session.view())
    };
    if let Err(error) = app.emit(VIEW_EVENT, view) {
        tracing::warn!(%error, "a gaveta não recebeu o estado");
    }
    result
}

/// Caminho do `config.toml`, criado com os valores iniciais se faltar.
pub fn config_file(app: &AppHandle) -> Result<PathBuf, Error> {
    let folder = app.path().app_config_dir().map_err(|e| Error::Io {
        stage: Stage::Configuration,
        action: "localizar",
        path: "config.toml".into(),
        source: std::io::Error::other(e),
    })?;
    let path = folder.join("config.toml");
    ensure_config_exists(&path)?;
    Ok(path)
}

/// Ferramentas da instalação; em desenvolvimento elas não existem, e vale o `PATH`.
fn tool_source(app: &AppHandle) -> Result<ToolSource, Error> {
    if cfg!(debug_assertions) {
        return Ok(ToolSource::system_path());
    }
    let resources = app.path().resource_dir().map_err(|e| Error::Io {
        stage: Stage::Dependencies,
        action: "localizar",
        path: BUNDLED_TOOLS.into(),
        source: std::io::Error::other(e),
    })?;
    Ok(ToolSource::Bundled(resources.join(BUNDLED_TOOLS)))
}

/// Inicia a conversão do arquivo selecionado em uma thread própria.
pub fn start(app: &AppHandle) {
    if let Some(job) = update(app, Session::start) {
        let app = app.clone();
        thread::spawn(move || run(&app, job));
    }
}

fn run(app: &AppHandle, job: Job) {
    let should_quit = match prepare(app, &job) {
        Err(error) => update(app, |session| session.fail(error)),
        Ok(None) => update(app, Session::abandon),
        Ok(Some(prepared)) => execute(app, &job, prepared),
    };
    if should_quit {
        app.exit(0);
    }
}

/// Configuração congelada, ferramentas verificadas e destino autorizado.
struct Prepared {
    settings: Settings,
    toolchain: Toolchain,
    request: Request,
}

/// Valida tudo antes de pedir o destino. `None` se o usuário desistir de salvar.
fn prepare(app: &AppHandle, job: &Job) -> Result<Option<Prepared>, Error> {
    let settings = Settings::load(&config_file(app)?)?;
    let source = tool_source(app)?;
    let toolchain = Toolchain::locate(&settings, &source, &job.cancel)?;
    update(app, |session| {
        session.set_step("Escolha onde salvar".into())
    });
    let Some((destination, overwrite)) = ask_destination(app, job) else {
        return Ok(None);
    };
    let request = Request {
        source: job.source.clone(),
        destination,
        overwrite,
    };
    Ok(Some(Prepared {
        settings,
        toolchain,
        request,
    }))
}

fn ask_destination(app: &AppHandle, job: &Job) -> Option<(PathBuf, Overwrite)> {
    let suggestion = suggested_pdf(&job.source);
    let mut dialog = app.dialog().file().set_title("Salvar PDF como");
    dialog = dialog.add_filter("Documento PDF", &["pdf"]);
    if let (Some(folder), Some(name)) = (suggestion.parent(), suggestion.file_name()) {
        dialog = dialog
            .set_directory(folder)
            .set_file_name(name.to_string_lossy());
    }
    if let Some(window) = app.get_webview_window(popover::LABEL) {
        dialog = dialog.set_parent(&window);
    }
    let chosen = dialog.blocking_save_file()?.into_path().ok()?;
    let destination = with_pdf_extension(chosen.clone());
    if !destination.exists() {
        return Some((destination, Overwrite::Forbidden));
    }
    // O “Salvar como” do Windows já confirmou a substituição do nome escolhido, mas
    // não a do nome que nós completamos com `.pdf`.
    let authorized = destination == chosen || confirm_overwrite(app, &destination);
    authorized.then_some((destination, Overwrite::Authorized))
}

fn confirm_overwrite(app: &AppHandle, destination: &std::path::Path) -> bool {
    let name = destination.file_name().unwrap_or_default();
    let question = format!(
        "“{}” já existe. Deseja substituí-lo?",
        name.to_string_lossy()
    );
    let buttons = MessageDialogButtons::OkCancelCustom("Substituir".into(), "Cancelar".into());
    let mut dialog = app.dialog().message(question).title("Salvar PDF como");
    if let Some(window) = app.get_webview_window(popover::LABEL) {
        dialog = dialog.parent(&window);
    }
    dialog
        .kind(MessageDialogKind::Warning)
        .buttons(buttons)
        .blocking_show()
}

fn execute(app: &AppHandle, job: &Job, prepared: Prepared) -> bool {
    let tools = Tools {
        converter: &prepared.toolchain.pandoc,
        typesetter: &prepared.toolchain.typst,
        merger: &LopdfMerger,
    };
    let show = |progress: Progress| {
        update(app, |session| session.set_step(progress.to_string()));
    };
    let (request, settings) = (&prepared.request, &prepared.settings);
    let report = convert(request, settings, tools, &job.cancel, &show);
    let destination = prepared.request.destination;
    update(app, |session| session.finish(destination, report))
}

/// Sai do app; com uma conversão em andamento, pede confirmação antes (RF-11).
pub fn quit(app: &AppHandle) {
    if !session(app).is_busy() {
        app.exit(0);
        return;
    }
    let buttons =
        MessageDialogButtons::OkCancelCustom("Cancelar e sair".into(), "Continuar".into());
    let handle = app.clone();
    app.dialog()
        .message("Uma conversão está em andamento. Deseja cancelá-la e sair?")
        .title("Dropcast")
        .kind(MessageDialogKind::Warning)
        .buttons(buttons)
        .show(move |confirmed| {
            // Se a conversão ainda roda, `run` fecha o app depois de limpar tudo.
            if confirmed && update(&handle, Session::request_quit) {
                handle.exit(0);
            }
        });
}
