"use strict";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWebviewWindow } = window.__TAURI__.webviewWindow;

const $ = (id) => document.getElementById(id);
const ui = {
  panel: $("panel"),
  emptyView: $("empty-view"),
  detailsView: $("details-view"),
  badge: $("badge"),
  name: $("file-name"),
  kind: $("file-kind"),
  warning: $("warning"),
  size: $("size"),
  sizeExact: $("size-exact"),
  mime: $("mime"),
  extension: $("extension"),
  source: $("source"),
  modified: $("modified"),
  path: $("path"),
  toast: $("toast"),
};

const SOURCE_LABELS = {
  content: "Pelo conteúdo",
  extension: "Pela extensão",
  unknown: "Não identificado",
};

// Incrementa a cada pedido; respostas de pedidos antigos são descartadas.
let requestId = 0;
let toastTimer;

/** Reinicia uma animação CSS removendo e recolocando a classe. */
function replay(element, className) {
  element.classList.remove(className);
  void element.offsetWidth;
  element.classList.add(className);
}

function showView(view) {
  const toDetails = view === "details";
  ui.emptyView.hidden = toDetails;
  ui.detailsView.hidden = !toDetails;
  ui.panel.classList.toggle("has-file", toDetails);
  replay(toDetails ? ui.detailsView : ui.emptyView, "enter");
}

function showToast(message, kind = "error") {
  clearTimeout(toastTimer);
  ui.toast.textContent = message;
  ui.toast.classList.toggle("info", kind === "info");
  ui.toast.hidden = false;
  toastTimer = setTimeout(() => (ui.toast.hidden = true), 4000);
}

/** Nome amigável e categoria (usada para a cor do selo) a partir do MIME type. */
function describe(mime) {
  const [type, subtype = ""] = mime.split("/");
  if (mime === "application/pdf") return ["Documento PDF", "doc"];
  if (/spreadsheet|excel|csv/.test(subtype)) return ["Planilha", "doc"];
  if (/presentation|powerpoint/.test(subtype)) return ["Apresentação", "doc"];
  if (/msword|wordprocessing|opendocument|rtf|epub/.test(subtype)) return ["Documento", "doc"];
  if (/zip|tar|gzip|7z|rar|bzip|xz|zstd|compress/.test(subtype)) return ["Arquivo compactado", "archive"];
  if (/executable|msdownload|elf|mach|sharedlib|deb|rpm|msi/.test(subtype)) return ["Programa", "other"];
  if (/json|xml|javascript|yaml|toml/.test(subtype)) return ["Texto estruturado", "doc"];
  switch (type) {
    case "image": return ["Imagem", "image"];
    case "video": return ["Vídeo", "video"];
    case "audio": return ["Áudio", "audio"];
    case "text": return ["Texto", "doc"];
    case "font": return ["Fonte", "other"];
    default: return ["Arquivo", "other"];
  }
}

function render(info) {
  const { mime, source, extensionMime, mismatch } = info.fileType;
  const [kindLabel, category] = describe(mime);

  ui.badge.textContent = (info.extension || "?").slice(0, 4).toUpperCase();
  ui.badge.dataset.category = category;
  ui.name.textContent = info.name;
  ui.name.title = info.name;
  ui.kind.textContent = kindLabel;

  ui.size.textContent = info.sizeHuman;
  ui.sizeExact.textContent = info.sizeExact;
  ui.mime.textContent = mime;
  ui.extension.textContent = info.extension ? `.${info.extension}` : "—";
  ui.source.textContent = SOURCE_LABELS[source] ?? source;
  ui.modified.textContent = info.modified ?? "—";
  ui.path.textContent = info.path;

  ui.warning.hidden = !mismatch;
  if (mismatch) {
    ui.warning.textContent = `A extensão sugere ${extensionMime}, mas o conteúdo parece ser ${mime}.`;
  }

  showView("details");
  replay(ui.badge, "pop");
}

async function run(task) {
  const id = ++requestId;
  ui.panel.setAttribute("aria-busy", "true");
  try {
    const info = await task();
    if (id === requestId && info) render(info);
  } catch (err) {
    if (id === requestId) showToast(String(err));
  } finally {
    if (id === requestId) ui.panel.removeAttribute("aria-busy");
  }
}

const inspectPath = (path) => run(() => invoke("inspect_path", { path }));
const pickFile = () => run(() => invoke("pick_file"));
const hideWindow = () => invoke("hide_window");

function clear() {
  requestId++;
  ui.toast.hidden = true;
  showView("empty");
}

function setDragging(active) {
  ui.panel.classList.toggle("is-dragging", active);
}

// ---------- Eventos ----------

$("pick").addEventListener("click", pickFile);
$("pick-again").addEventListener("click", pickFile);
$("clear").addEventListener("click", clear);
$("close").addEventListener("click", hideWindow);

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") hideWindow();
});

// O drop nativo do Tauri entrega caminhos completos (o DnD do HTML5 não).
getCurrentWebviewWindow().onDragDropEvent(({ payload }) => {
  switch (payload.type) {
    case "enter":
    case "over":
      setDragging(true);
      break;
    case "leave":
      setDragging(false);
      break;
    case "drop": {
      setDragging(false);
      const paths = payload.paths ?? [];
      if (paths.length === 0) return;
      inspectPath(paths[0]).then(() => {
        if (paths.length > 1) showToast("Vários arquivos soltos: mostrando o primeiro.", "info");
      });
      break;
    }
  }
});

listen("popover-shown", () => replay(ui.panel, "appear"));
