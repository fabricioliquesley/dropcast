"use strict";

// A gaveta só desenha a `View` enviada pelo Rust (session.rs); não guarda estado próprio.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWebviewWindow } = window.__TAURI__.webviewWindow;

const $ = (id) => document.getElementById(id);
const panel = $("panel");
const toast = $("toast");

let toastTimer;

/** Reinicia uma animação CSS removendo e recolocando a classe. */
function replay(element, className) {
  element.classList.remove(className);
  void element.offsetWidth;
  element.classList.add(className);
}

function showToast(message) {
  clearTimeout(toastTimer);
  toast.textContent = message;
  toast.hidden = false;
  toastTimer = setTimeout(() => (toast.hidden = true), 5000);
}

/** Título, texto e aviso exibidos em cada fase. */
function describe(view) {
  switch (view.phase) {
    case "running":
      return { title: view.cancelling ? "Cancelando…" : "Gerando PDF", text: view.step };
    case "done":
      return { title: "PDF gerado", text: view.output.name, notice: view.notice };
    case "failed":
      return { title: `Falha: ${view.stage}`, text: view.message, notice: view.notice };
    case "cancelled":
      return { title: "Conversão cancelada", text: "Nenhum PDF foi criado ou alterado." };
    default:
      return { title: "", text: "Pronto para gerar o PDF." };
  }
}

function setText(id, text) {
  $(id).textContent = text ?? "";
  $(id).hidden = !text;
}

function render(view) {
  const { phase, file } = view;
  const { title, text, notice } = describe(view);
  const running = phase === "running";
  const changedView = $("file-view").hidden === Boolean(file);

  panel.dataset.phase = phase;
  panel.classList.toggle("has-file", Boolean(file));
  $("empty-view").hidden = Boolean(file);
  $("file-view").hidden = !file;
  setText("file-name", file?.name);
  setText("file-folder", file?.folder);
  $("file-name").title = file?.name ?? "";

  setText("status-title", title);
  setText("status-text", text);
  setText("status-notice", notice);
  $("progress").hidden = !running;
  $("details").hidden = phase !== "failed";
  $("details").open = false;
  $("details-text").textContent = view.details ?? "";

  // As ações de abrir só existem depois de uma publicação bem-sucedida (PRD §6).
  $("ready-actions").hidden = running || phase === "done";
  $("running-actions").hidden = !running;
  $("done-actions").hidden = phase !== "done";
  $("cancel").disabled = Boolean(view.cancelling);
  $("generate").textContent = phase === "ready" ? "Gerar PDF" : "Tentar de novo";
  $("clear").hidden = !file || running;

  if (changedView) replay(file ? $("file-view") : $("empty-view"), "enter");
}

async function call(command, args) {
  try {
    await invoke(command, args);
  } catch (error) {
    showToast(String(error));
  }
}

async function copyDetails() {
  try {
    await navigator.clipboard.writeText($("details-text").textContent);
    $("copy").textContent = "Copiado";
    setTimeout(() => ($("copy").textContent = "Copiar detalhes"), 1500);
  } catch {
    // Sem acesso à área de transferência, deixa o texto pronto para Ctrl+C.
    getSelection().selectAllChildren($("details-text"));
    showToast("Texto selecionado: pressione Ctrl+C para copiar.");
  }
}

// ---------- Eventos ----------

const COMMANDS = {
  pick: "pick_file",
  change: "pick_file",
  generate: "generate_pdf",
  cancel: "cancel_conversion",
  clear: "clear_file",
  close: "hide_window",
  "open-pdf": "open_pdf",
  "open-folder": "open_folder",
  "open-config": "open_config",
};
for (const [id, command] of Object.entries(COMMANDS)) {
  $(id).addEventListener("click", () => call(command));
}
$("copy").addEventListener("click", copyDetails);

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") call("hide_window");
});

// O drop nativo do Tauri entrega caminhos completos (o DnD do HTML5 não).
getCurrentWebviewWindow().onDragDropEvent(({ payload }) => {
  panel.classList.toggle("is-dragging", payload.type === "enter" || payload.type === "over");
  if (payload.type === "drop" && payload.paths?.length) {
    call("select_paths", { paths: payload.paths });
  }
});

listen("popover-shown", () => replay(panel, "appear"));

// Escuta antes de pedir o estado, para não perder uma mudança entre os dois.
listen("view-changed", ({ payload }) => render(payload))
  .then(() => invoke("current_view"))
  .then(render)
  .catch((error) => showToast(String(error)));
