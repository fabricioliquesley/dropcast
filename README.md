# File Peek

App que vive na bandeja do sistema (Windows 10/11). Um clique no ícone abre um
popover logo abaixo dele para inspecionar um arquivo: nome, tipo MIME, tamanho, data de modificação e caminho.
Lê só os metadados e os primeiros 8 KiB do arquivo.

Stack: **Tauri 2** (Rust + webview do sistema), UI em HTML/CSS/JS puro, sem Node.

## Estrutura

```
Cargo.toml                  workspace
crates/file-info/           lógica de metadados (sem UI, testável em qualquer máquina)
  src/lib.rs                inspect(), FileInfo, FileInfoError
  src/size.rs               formatação de tamanho (+ testes)
  src/detect.rs             detecção de tipo: magic bytes → extensão → heurística de texto (+ testes)
src-tauri/                  app desktop
  src/main.rs               builder, plugins, single-instance, --show
  src/popover.rs            criação, posicionamento e mostrar/esconder do popover
  src/tray.rs               ícone e menu da bandeja
  src/commands.rs           comandos chamados pela UI
  capabilities/default.json permissões da webview
  tauri.conf.json           configuração e empacotamento
  icons/                    ícones (gerados; troque com `cargo tauri icon arquivo.png`)
ui/                         index.html, styles.css, main.js
```

## Dependências de sistema

Só Windows 10/11 é suportado por enquanto.

- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)
  com a carga de trabalho "Desenvolvimento para desktop com C++".
- WebView2: já vem no Windows 11 e no Windows 10 atualizado. O instalador baixa se faltar.
- Rust com o toolchain MSVC: `rustup default stable-msvc`.

```sh
# Rust 1.80+ (https://rustup.rs) e o CLI do Tauri:
cargo install tauri-cli --version "^2.13" --locked
```

## Rodar e testar

```sh
cargo test -p file-info    # testes da lógica; não precisa de WebKit/GTK
cargo tauri dev            # app em modo dev, recarrega ao salvar a UI
```

O app inicia só com o ícone na bandeja. Para abrir o popover já na inicialização,
passe `--show` (ex.: `cargo tauri dev -- -- --show`).

## Gerar instaladores

```sh
cargo tauri build
```

Os artefatos ficam em `target/release/bundle/`:

| Formato | Pasta |
|---|---|
| `.msi` (WiX) | `bundle/msi/` |
| `.exe` (NSIS, instala por usuário, sem admin) | `bundle/nsis/` |

- WiX e NSIS são baixados automaticamente pelo Tauri na primeira build.
- Para só um formato: `cargo tauri build --bundles nsis` (ou `msi`).
- Sem assinatura de código, o Windows SmartScreen vai avisar na instalação.

## Limitações conhecidas

- Windows 10: cantos retos (o arredondamento nativo só existe no Windows 11).
- Linux e macOS: sem suporte por ora; o foco é o Windows.
