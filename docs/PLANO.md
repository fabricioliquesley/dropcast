# Plano incremental — Conversor DOCX → PDF (base: File Peek, Tauri 2)

Cada etapa termina com algo executável e testável; a lógica fica no novo crate `crates/course-pdf`, sem depender da UI.

## Etapa 0 — Preparação
- Criar `crates/course-pdf` no workspace; montar fixtures `.docx` (referência CA-01, sem abertura CA-02, sem `Título 1` CA-03).
- Pronto quando: `cargo test` roda no crate vazio e as fixtures estão versionadas.

## Etapa 1 — Spike do pipeline por CLI (marco 1 do PRD)
- Binário `course-pdf-cli in.docx out.pdf` chamando `pandoc` (`--extract-media`, saída JSON AST) e `typst compile`.
- Divisão estrutural sobre o AST do Pandoc (Header nível 1), não por regex em `#`; abertura só se houver conteúdo.
- Template padrão `.typ` recebendo tipo, título, posição e conteúdo; um PDF por parte; merge com `lopdf` em ordem por índice.
- Pronto quando: CA-01, CA-02 e CA-03 passam pela CLI, com imagens e tabela legíveis.

## Etapa 2 — Núcleo robusto e testável
- Tipos `Part { kind, title, index }`, `Plan`, erros com etapa + título da lição (`thiserror`).
- Resolução de mídias com caminhos absolutos ou relativos à pasta de trabalho de cada parte.
- Publicação atômica: compilar em pasta temporária, gravar `.pdf.tmp` ao lado do destino e renomear só no fim (RF-09).
- Testes unitários de divisão, ordenação (independente de nomes/números) e publicação.

## Etapa 3 — Configuração e dependências
- `config.toml` em `%APPDATA%`, criado com padrões; campos: template, retenção, caminhos de pandoc/typst.
- Validação com erro por campo; detecção via PATH e locais comuns do Windows; snapshot imutável por execução (CA-05, CA-10).

## Etapa 4 — Integração com a gaveta
- Trocar inspeção de metadados por “Gerar PDF”; rejeitar seleção múltipla (CA-04).
- Diálogo “Salvar como” com sugestão de nome/pasta e confirmação de substituição (CA-11).
- Execução em task de fundo; estado global com eventos Tauri (`Lição 3 de 12 — …`), reidratado ao reabrir (CA-06).
- Resultado com “Abrir PDF” e “Abrir pasta”; botão “Abrir configurações”.

## Etapa 5 — Falhas, cancelamento e retenção
- Token de cancelamento que mata processos filhos; uma execução por vez; confirmação ao “Sair” (RF-11, CA-08).
- Diagnóstico curto + “Ver detalhes” copiável com stderr, sem conteúdo do curso (CA-07).
- Retenção em pasta única por execução, marcada `-incompleto` na falha, descartada no cancelamento (CA-09).

## Etapa 6 — Aceite e documentação
- Rodar CA-01…CA-12 no Windows; testar template personalizado (CA-12).
- README: convenção `Título 1`, instalação de Pandoc/Typst, campos do config, contrato do template, limites de fidelidade.
- Renomear o app (File Peek → Dropcast) e ajustar bundle msi/nsis.

---

# Versão 1.1 — Pandoc e Typst no instalador

Cobre RF-03, RF-14 e RF-15 do PRD. As etapas 0 a 6 (MVP) estão concluídas.

## Decisões

| Tema | Decisão | Motivo |
|---|---|---|
| Como incluir | `bundle.resources` do Tauri, em `ferramentas/` na pasta do app | Permite levar as licenças junto. Embutir no executável exigiria extrair cerca de 300 MB em disco. |
| Quando incluir | Configuração à parte, `src-tauri/tauri.bundle.conf.json`, usada só no build do instalador | O `tauri-build` exige os recursos já na compilação; no `tauri.conf.json`, `cargo test --workspace` falharia sem o download. |
| Origem | Pacotes oficiais do GitHub, com versão e SHA-256 fixos no script de download | Build reproduzível e protegido contra troca do arquivo. |
| Git | Os binários não são versionados | O `pandoc.exe` tem 251 MB, acima do limite de 100 MB por arquivo do GitHub. |
| Ordem de busca | Caminho do `config.toml`, depois a ferramenta incluída. `PATH` só no build de desenvolvimento e na CLI | Usar outra versão sem avisar mudaria o PDF conforme a máquina. |
| Campos `pandoc` e `typst` | Mantidos, opcionais | Campos desconhecidos são rejeitados; removê-los invalidaria os `config.toml` existentes. |

Pacotes de partida, nas versões já testadas no MVP:

| Pacote | Download | Executável | SHA-256 do pacote |
|---|---|---|---|
| `pandoc-3.15-windows-x86_64.zip` | 46 MB | 251 MB | `e2a4ef90759932b574f4e4afcf624b7f8b9b14cbba8744e86266a9096d351247` |
| `typst-x86_64-pc-windows-msvc.zip` (0.15.1) | 22 MB | 52 MB | `19ce3551153c2fe7ee9fa2f95208310c8f4d3209fedb699e0333faf8913f6736` |

Medido em um build de teste do `.exe` (NSIS, compilado no Linux): instalador de 43 MiB e 308 MB em disco. Falta medir o `.msi`, no Windows.

## Etapa 7 — Usar as ferramentas incluídas
- Ajustar o `CLAUDE.md`: trocar "Nunca embuta" pela regra nova (incluir no instalador, nunca no Git) e tirar a ferramenta instalada à parte da descrição do projeto.
- `deps.rs`: `SearchFolders` passa a aceitar a pasta das ferramentas incluídas. Remover a lista de locais comuns do Windows, que perde a função.
- `error.rs`: separar os casos. Ferramenta incluída ausente ou quebrada pede reinstalação; caminho do `config.toml` com problema aponta o campo.
- App: em release, buscar só em `ferramentas/`, resolvida pelo `resource_dir` do Tauri; em desenvolvimento, usar o `PATH`.
- `assets/config.toml`: o comentário passa a dizer que vazio usa a versão incluída.
- Testes sem Pandoc nem Typst reais: prioridade do caminho explícito, ausência sem recorrer ao `PATH`, as duas mensagens de erro e leitura de um `config.toml` da versão 1.0.
- Pronto quando: os testes passam e um app em release, com as ferramentas copiadas à mão para `ferramentas/`, converte com o `PATH` sem Pandoc nem Typst.

## Etapa 8 — Instalador completo
- `scripts/baixar-ferramentas.ps1`: baixa, confere o SHA-256 e extrai executáveis, licenças e avisos em `src-tauri/ferramentas/` (no `.gitignore`). Idempotente, sem interação, e falha se o hash divergir.
- `tauri.bundle.conf.json` com o mapa de recursos. Build: `cargo tauri build --config src-tauri/tauri.bundle.conf.json`.
- Incluir `LICENCAS.txt`, com versões, licenças e onde obter o código-fonte de cada ferramenta.
- Subir a versão do app para `1.1.0` em `Cargo.toml` e `tauri.conf.json`.
- Medir o tamanho dos instaladores e a primeira conversão após instalar. O antivírus pode demorar a examinar o `pandoc.exe`, e a verificação inicial tem limite de 20 s; ajustar se for preciso.
- Pronto quando: `.msi` e `.exe` instalam em um Windows sem as ferramentas e convertem o curso de referência sem rede (CA-13).

## Etapa 9 — Publicação automática no GitHub
- `.github/workflows/release.yml`, em `windows-latest`, disparado por tag `v*`: confere tag e versão, roda fmt, clippy e testes, baixa as ferramentas e gera os instaladores.
- Rodar também os testes de aceite, com `src-tauri/ferramentas/` no início do `PATH` e o Poppler instalado no runner. Assim, as versões testadas são as distribuídas.
- Anexar à Release só os dois instaladores e citar as versões incluídas no texto. O código-fonte do Pandoc fica em uma Release própria (`fontes-pandoc-<versão>`), com link na página da versão (RF-15).
- Pronto quando: uma tag de pré-lançamento (`v1.1.0-rc.1`) publica tudo. A conferência da versão aceita o sufixo `-rc.N`, porque o `.msi` só admite versão numérica.

## Etapa 10 — Aceite e documentação
- Executar CA-05 e CA-13 a CA-16 no Windows, com `.msi` e `.exe`; repetir CA-01, CA-07 e CA-08 no app instalado.
- README: retirar a instalação de Pandoc e Typst do uso normal e mantê-la em Desenvolvimento; documentar versões incluídas, licenças, script, build do instalador e como publicar; atualizar as tabelas de configuração e de critérios.
- Pronto quando: todos os critérios estão mapeados a um teste ou passo manual, e a tag `v1.1.0` está publicada.

## Riscos
- **Licença do Pandoc (GPL):** o app o executa como processo separado, o que em geral permite manter o Dropcast em MIT. Ainda assim, há obrigações ao redistribuir. O binário também embute bibliotecas Haskell, e o código-fonte do Pandoc não fixa as versões delas: o build oficial as resolve na hora e só as imprime no log do CI. Por isso, a Release `fontes-pandoc-<versão>` leva também essa lista e o código dessas bibliotecas e do GHC (`scripts/fontes-pandoc/`).
- **Antivírus:** pode bloquear ou remover um executável incluído. A mensagem de erro deve orientar a reinstalação.
- **WebView2:** se faltar, o instalador ainda o baixa. O CA-13 desliga a rede só depois da instalação.
- **Atualização das ferramentas:** correções de segurança do Pandoc e do Typst passam a depender de uma nova versão do Dropcast. Atualizar é trocar versão e hash no script e rodar o aceite.
