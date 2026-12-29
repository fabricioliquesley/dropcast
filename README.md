# Dropcast

App de bandeja (Windows 10/11) que transforma um curso em `.docx` em um único PDF:
uma abertura, quando houver, e uma lição para cada `Título 1`.

Fluxo: DOCX → Pandoc (AST JSON e mídias) → divisão → Typst (um PDF por parte) →
consolidação → publicação atômica.

## Baixar e instalar

Na [versão mais recente](https://github.com/fabricioliquesley/dropcast/releases/latest),
baixe o `.exe` e execute-o. O `.msi` é a alternativa para instalar em toda a máquina. O
Pandoc e o Typst já vêm incluídos; não é preciso instalar mais nada.

O instalador não é assinado, então o SmartScreen do Windows avisa na instalação.

## Preparar o documento no Word

- Aplique o estilo **Título 1** ao título de cada lição (Página Inicial › Estilos).
  Negrito ou letra maior não contam. Sem nenhum `Título 1`, nada é gerado.
- O que vem antes do primeiro `Título 1` vira a abertura, sem número. Isso inclui a
  capa com os estilos Título e Subtítulo.
- Linhas vazias com o estilo `Título 1` são ignoradas.
- Digite a numeração no próprio título (`Lição 01 — Instalação`). Veja os limites
  abaixo sobre a numeração automática.

## Pandoc e Typst

O app usa o Pandoc e o Typst da pasta `ferramentas`, ao lado do executável, e ignora
outras cópias instaladas na máquina. Para usar outra versão, informe o caminho no
`config.toml`.

| Ferramenta incluída | Licença | Código-fonte |
|---|---|---|
| Pandoc 3.15 | GPL 2.0 ou posterior | [jgm/pandoc](https://github.com/jgm/pandoc/tree/3.15) |
| Typst 0.15.1 | Apache 2.0 | [typst/typst](https://github.com/typst/typst/tree/v0.15.1) |

O instalador traz o `LICENCAS.txt` na pasta do app e os textos completos em
`ferramentas\licencas`.

## Configuração

“Abrir configurações” abre `%APPDATA%\dev.fls.dropcast\config.toml`, criado na
primeira vez. O arquivo é lido a cada “Gerar PDF”; mudanças valem para a próxima
conversão, sem reiniciar.

| Campo | Padrão | Uso |
|---|---|---|
| `template` | `''` (incluído) | Caminho completo de um template `.typ` |
| `reter_intermediarios` | `false` | Guarda Markdown, mídias, Typst e PDFs por parte |
| `pandoc` | `''` (incluído) | Caminho completo do `pandoc.exe` |
| `typst` | `''` (incluído) | Caminho completo do `typst.exe` |
| `tempo_limite_segundos` | `300` | Limite de cada chamada ao Pandoc ou ao Typst |

Use aspas simples nos caminhos: `'C:\Cursos\meu.typ'`. Com aspas duplas, a `\` teria
de ser duplicada.

Com a retenção ativa, cada execução cria uma pasta ao lado do PDF, como
`curso-intermediarios-001`. Se a conversão falhar, o nome termina em `-incompleto`.
Ao cancelar, nada é guardado.

## Template

Copie [`crates/course-pdf/assets/template.typ`](crates/course-pdf/assets/template.typ)
e aponte `template` para a cópia. O arquivo deve definir a função `parte`, chamada uma
vez para cada parte:

| Parâmetro | Valor |
|---|---|
| `tipo` | `"abertura"` ou `"lição"` |
| `titulo` | Texto original do `Título 1`, ou `none` na abertura |
| `posicao` | Número da lição a partir de 1, ou `none` na abertura |
| `conteudo` (posicional) | Conteúdo da parte |

- O título já está em `conteudo`, como título de nível 1. Estilize-o com
  `show heading.where(level: 1)`; escrever `titulo` no corpo o duplicaria.
- O template precisa ser um único arquivo: ele é copiado para a pasta de trabalho, e
  imagens ou importações relativas a ele não são encontradas.
- A redução de imagens largas é feita pelo template padrão. Mantenha essa regra na cópia.

[`exemplos/template-ca12.typ`](exemplos/template-ca12.typ) é um exemplo pronto, com
visual bem diferente do padrão. Serve para conferir o CA-12.

## Limites de fidelidade

- **Numeração automática do Word** (listas multinível ligadas ao `Título 1`) não vai
  para o PDF, porque o Pandoc a descarta. Números digitados são preservados.
- Fontes, margens, cores e paginação vêm do template, não do Word.
- Links para outra lição viram texto comum. Links dentro da lição e externos funcionam.
- Imagens em formatos que o Typst não lê, como EMF e WMF, interrompem a conversão com
  a indicação da lição. Troque-as por PNG, JPEG ou SVG.
- Caixas de texto, células mescladas e quebras manuais de página não têm garantia.
- Não há sumário consolidado; a contagem de páginas recomeça em cada parte.

## Desenvolvimento

Requer Rust (toolchain MSVC), Microsoft C++ Build Tools e WebView2. A CLI, os testes de
aceite e o `cargo tauri dev` usam o Pandoc e o Typst do `PATH`:

```sh
winget install --id JohnMacFarlane.Pandoc
winget install --id Typst.Typst
```

```sh
cargo test --workspace                                    # sem Pandoc nem Typst
cargo test -p course-pdf --test aceite -- --ignored       # aceite; ver abaixo
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p course-pdf --bin course-pdf-cli -- curso.docx curso.pdf

cargo install tauri-cli --version "^2.13" --locked
cargo tauri dev -- -- --show                              # abre já com a gaveta
```

### Gerar o instalador

No Windows, em PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\baixar-ferramentas.ps1
cargo tauri build --config src-tauri/tauri.bundle.conf.json
```

O script baixa os pacotes oficiais do Pandoc e do Typst, confere o SHA-256 e os extrai
em `src-tauri/ferramentas/`, fora do Git. O `.msi` e o `.exe` saem em
`target/release/bundle`. Sem o `--config`, o build gera só o executável, para nunca
produzir um instalador sem as ferramentas.

### Publicar uma versão

Com a versão nova em `Cargo.toml` e `src-tauri/tauri.conf.json`, já na `main`:

```sh
git tag v1.1.0          # ou v1.1.0-rc.1, para um pré-lançamento
git push origin v1.1.0
```

O workflow [`release.yml`](.github/workflows/release.yml) confere a tag, roda os testes
(inclusive os de aceite, com as ferramentas distribuídas) e publica a Release com os
instaladores. PRs que mudam o empacotamento passam pelas mesmas etapas, sem publicar.

O código-fonte do Pandoc, que a GPL obriga a oferecer, fica em uma Release própria,
`fontes-pandoc-<versão>`. O workflow a cria quando ela ainda não existe. Não a apague
enquanto houver um instalador publicado com essa versão do Pandoc.

### Atualizar o Pandoc ou o Typst

1. Troque versão e SHA-256 em `scripts/baixar-ferramentas.ps1` e a versão em
   `src-tauri/LICENCAS.txt` (também no link `fontes-pandoc-`) e neste README.
2. No caso do Pandoc, atualize também `scripts/baixar-fontes-pandoc.sh` e
   `scripts/fontes-pandoc/`. As versões das bibliotecas vêm do `cabal freeze` no log do
   build oficial para Windows; o GitHub apaga esses logs depois de um tempo.

Os testes de aceite usam Pandoc, Typst e `pdftotext` (Poppler) reais no `PATH`. A CLI
aceita `--config config.toml` e `--substituir`; sem esta, nunca troca um PDF existente.

```
crates/course-pdf/   pipeline, sem UI (e o binário course-pdf-cli)
src-tauri/           bandeja, diálogos, comandos e estado da gaveta (session.rs)
ui/                  HTML/CSS/JS puro; só desenha o estado recebido
exemplos/            template de exemplo, usado também no teste do CA-12
scripts/             ferramentas incluídas, código-fonte do Pandoc e publicação
docs/                requisitos (PRD.md) e plano por etapas (PLANO.md)
```

O log fica em `app.log`, na pasta de logs do app
(`%LOCALAPPDATA%\dev.fls.dropcast\logs`), em JSON e sem títulos, caminhos ou
conteúdo do curso.

## Critérios de aceite

| CA | Automatizado | Passo manual no Windows |
|---|---|---|
| 01, 02, 03 | `tests/aceite.rs` | — |
| 04 | `intake.rs` (doctest) | Arrastar dois arquivos: aviso, nada é selecionado |
| 05 | `aceite.rs`, `config.rs`, `deps.rs` | Renomear `ferramentas\typst.exe` e converter; depois, pôr um caminho inválido em `pandoc` |
| 06 | — | Fechar a gaveta durante a conversão e reabrir pela bandeja |
| 07 | `aceite.rs`, `pipeline_tests.rs` | “Ver detalhes” › “Copiar detalhes” e colar |
| 08 | `aceite.rs`, `process.rs`, `pipeline_tests.rs`, `session.rs` | Cancelar com PDF existente no destino |
| 09 | `aceite.rs`, `pipeline_tests.rs`, `retention.rs` | — |
| 10 | `config.rs` | Editar o `config.toml` durante uma conversão |
| 11 | `aceite.rs`, `publish.rs` | Recusar e aceitar a substituição no “Salvar como” |
| 12 | `aceite.rs` | Apontar `template` para `exemplos/template-ca12.typ` e comparar com o PDF padrão |
| 13 | `aceite.rs`, com as ferramentas distribuídas (`release.yml`) | Em um Windows sem Pandoc nem Typst, instalar, desligar a rede e converter `referencia.docx`; com o `.exe` e com o `.msi` |
| 14 | `deps.rs` | Com outras versões no `PATH`, converter; depois, indicar uma delas no `config.toml` e converter de novo |
| 15 | `config.rs` | Instalar por cima da versão anterior com o `config.toml` editado; depois, desinstalar e conferir que só a pasta `ferramentas` do app sumiu |
| 16 | — | Procurar `LICENCAS.txt` e `ferramentas\licencas` na pasta instalada; na Release, as versões incluídas e o link para o código-fonte do Pandoc |

O `referencia.docx` está em `crates/course-pdf/tests/fixtures/`.

Confira também “Sair” na bandeja durante uma conversão, que deve pedir confirmação.
