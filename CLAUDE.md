Contexto e requisitos vêm do `docs/PRD.md` e do `docs/PLANO.md`. Leia os dois antes
de começar. Se houver conflito com este arquivo, o PRD vence no O QUE construir;
este arquivo vence no COMO.

## Projeto

Dropcast: conversor de cursos DOCX → PDF. App desktop de bandeja (Tauri 2, Rust, Windows),
baseado no File Peek. Fluxo: `.docx` → Pandoc (AST JSON + mídias) → divisão por
`Título 1` → Typst (um PDF por parte) → merge com `lopdf` → publicação atômica.

- `crates/course-pdf`: toda a lógica do pipeline. Não depende de UI nem de Tauri.
- App Tauri: só UI, diálogos, eventos, bandeja e estado global. Sem regra de
  negócio.
- Pandoc e Typst são executáveis externos, incluídos no instalador em versões
  fixas (RF-14). Nunca os embuta no binário do app nem os versione no Git.
- Fora do escopo (PRD §8): Linux/macOS, lote/fila, prévia, tela de preferências,
  sumário consolidado, links entre lições. Não implemente.

## Fluxo de trabalho (XP)

- Trabalhe com autonomia. Decida, registre a decisão na descrição do PR e siga.
  Pergunte só se o PRD for ambíguo em uma regra de negócio e um palpite errado
  sair caro.
- Siga as etapas do PLANO em ordem. Cada etapa termina com algo executável e
  testável. Não pule para a UI antes de CA-01, CA-02 e CA-03 passarem pela CLI.
- Passos pequenos: um comportamento, um teste, um commit.
- TDD: teste falhando, código mais simples que passa, depois refatore com os
  testes verdes.
- Design simples e YAGNI: construa só o que o PRD pede. Sem abstrações
  especulativas.
- Refatoração em commits separados dos de comportamento.
- Nunca ignore, desabilite ou apague um teste que falha para ficar verde.
- Mantenha o build verde em todo commit. Trabalhe em branch e abra PRs pequenos.
- Antes de encerrar, rode `cargo fmt --check`, `cargo clippy -- -D warnings` e
  `cargo test --workspace`, e mostre a saída.

## Commits (Conventional Commits)

Formato: `<tipo>(<escopo opcional>): <descrição>`

- Tipos: `feat`, `fix`, `refactor`, `test`, `docs`, `build`, `ci`, `chore`,
  `perf`, `style`, `revert`.
- Escopos sugeridos: `course-pdf`, `split`, `merge`, `publish`, `config`,
  `deps`, `cli`, `ui`, `tray`, `cancel`, `template`.
- Descrição no imperativo, minúscula, sem ponto final, até 72 caracteres, dizendo
  o PORQUÊ quando não for óbvio.
- Mudança incompatível: `!` após o escopo e rodapé `BREAKING CHANGE: ...`.
- Referencie CA/RF no corpo ou rodapé quando aplicável (ex.: `Refs: RF-09, CA-08`).
- Um commit = uma mudança lógica. Comportamento e refatoração nunca no mesmo
  commit.
- Exemplos:
  - `test(split): cobre documento sem Título 1 (CA-03)`
  - `feat(split): divide partes por Header nível 1 no AST`
  - `fix(publish): preserva PDF existente quando a compilação falha`
  - `refactor(merge): extrai ordenação por índice`
  - `docs: documenta contrato do template no README`

## Regras de domínio (invariantes do PRD)

- Divida pelo AST do Pandoc (Header nível 1). Nunca por regex em linhas com `#`.
- Conteúdo antes do primeiro `Título 1` vira abertura, sem numeração. Sem
  conteúdo, sem abertura. Sem nenhum `Título 1`, aborte com erro que explica como
  marcar as lições no Word (RF-05, RF-06).
- Ordem do merge: abertura, depois lições, pelo índice de origem. Nunca por nome
  de arquivo nem por número no título (RF-08).
- Não altere nem numere títulos. Texto e numeração originais são preservados.
- Publicação atômica: compile em pasta temporária, grave `.pdf.tmp` ao lado do
  destino e renomeie só no fim. Falha ou cancelamento nunca deixam PDF parcial
  nem alteram PDF preexistente (RF-09).
- Substituir destino existente só com autorização explícita do usuário.
- A configuração é lida e validada uma vez por execução e congelada em um
  snapshot imutável. Mudanças valem só para a próxima execução (CA-10).
- Uma conversão por vez, sem fila. O cancelamento mata os processos filhos.
- Retenção de intermediários: pasta única por execução, sufixo `-incompleto` na
  falha, descarte no cancelamento.
- Diagnóstico: etapa + título da lição + stderr copiável. Nunca inclua o
  conteúdo do curso.

## Estilo de código

- Funções de 4 a 20 linhas. Divida se passar disso.
- Arquivos abaixo de 500 linhas. Divida por responsabilidade.
- Uma coisa por função, uma responsabilidade por módulo (SRP).
- Nomes específicos e únicos. Evite `data`, `handler`, `Manager`, `utils`.
- Tipos explícitos. Modele o domínio (`Part { kind, title, index }`, `Plan`,
  `PartKind`) em vez de tuplas, `String` solta ou `serde_json::Value` fora da
  borda de parsing.
- Sem `unwrap()`/`expect()` fora de testes. Sem `unsafe` sem justificativa no PR.
- Erros com `thiserror` no crate; cada erro leva etapa, título da lição (quando
  houver) e o valor ofensivo com o formato esperado.
- Retornos antecipados em vez de `if` aninhado. No máximo 2 níveis de
  indentação.
- Sem duplicação. Extraia lógica compartilhada.
- Formatação e lint: `rustfmt` e `clippy` (`-D warnings`) antes de cada commit.
  Não discuta estilo além disso.

## Comentários

- Preserve comentários existentes ao refatorar.
- Escreva o PORQUÊ, não o QUÊ.
- Funções públicas: `///` com intenção e um exemplo de uso (doctest quando fizer
  sentido).
- Cite issue/SHA/requisito (`RF-09`, `CA-03`) quando uma linha existe por causa
  de um bug ou restrição específica.

## Testes

- Um comando roda tudo: `cargo test --workspace`. Documente no README.
- Toda função nova tem teste. Correção de bug começa por um teste de regressão.
- Teste comportamento, não implementação.
- Fixtures `.docx` versionadas: referência (CA-01), sem abertura (CA-02), sem
  `Título 1` (CA-03). Adicione novas em vez de editar as existentes.
- Isole I/O externo (Pandoc, Typst, sistema de arquivos, relógio, diálogos) atrás
  de traits do projeto, com fakes nomeados (`FakePandoc`, `FakeTypst`,
  `FakeClock`), não stubs inline.
- Testes unitários cobrem divisão, ordenação e publicação sem exigir Pandoc ou
  Typst instalados. Testes de integração que os usam ficam marcados e
  documentados (`#[ignore]` só com motivo explícito e comando para rodá-los).
- Caminhos de falha também têm teste: ferramenta ausente, config inválida,
  timeout, compilação que falha em uma lição, cancelamento, docx malformado.
- F.I.R.S.T.: rápidos, independentes, repetíveis, autoverificáveis, oportunos.
- Os critérios CA-01…CA-16 são a definição de pronto; mapeie cada um a um teste
  ou a um passo manual documentado.

## Dependências e configuração

- Injete dependências por construtor/parâmetro, não por estado global.
- Encapsule Pandoc, Typst e `lopdf` atrás de traits finas do projeto.
- Centralize a configuração (`config.toml` em `%APPDATA%`, caminhos, template,
  retenção, timeouts) em um único módulo, com validação que indica o campo
  inválido.
- Toda chamada a processo externo tem timeout e é cancelável. Retry com backoff
  só se for idempotente.
- Caminhos de mídia: absolutos ou relativos à pasta de trabalho de cada parte.
  Use `PathBuf`/`Path`, nunca concatenação de strings. Considere espaços e
  acentos no Windows.
- Adicione dependência (crate) só quando ela claramente vence escrever o código;
  justifique no PR.
- Valide a entrada nas bordas e falhe rápido (um `.docx`; rejeite seleção
  múltipla, CA-04).

## Estrutura

- Siga as convenções do Cargo workspace e do Tauri 2.
- Documentação e planejamento ficam em `docs/`: `PRD.md`, `PLANO.md` e, fora do Git,
  `RETOMADA.md` (estado do trabalho e testes pendentes; leia ao retomar). Só o
  `README.md` e este arquivo ficam na raiz.
- Prefira módulos pequenos e focados (ex.: `split`, `typst_render`, `merge`,
  `publish`, `config`, `deps`, `cancel`) a arquivos gigantes.
- A UI se comunica com o pipeline por comandos e eventos Tauri. Tarefas longas
  rodam em background, nunca na thread da UI.
- O setup deve ser idempotente e rodar sem interface em máquina limpa.

## Logs

- JSON estruturado (`tracing`) para depuração. Nunca registre segredos, dados
  pessoais nem conteúdo do curso.
- Texto simples apenas para saída da CLI voltada ao usuário.

## Git e PRs

- Branch por etapa do PLANO; PR pequeno com descrição de decisões, dependências
  novas e critérios CA cobertos.
- Nunca commite segredos, `.env`, binários de Pandoc/Typst nem artefatos
  gerados (`target/`, PDFs de saída, pastas de retenção).
- Atualize o README quando comportamento, comandos ou setup mudarem. Conteúdo
  exigido pelo PRD: convenção `Título 1`, versões incluídas de Pandoc/Typst e
  suas licenças, campos do `config.toml`, contrato do template e limites de
  fidelidade.

## Ações destrutivas (exigem aprovação)

Pergunte antes de: apagar arquivos ou dados do usuário, `rm -rf`, force-push,
reescrever histórico compartilhado, migrações destrutivas ou qualquer ação
irreversível fora do repositório. O restante: prossiga.

Dentro do app, siga o mesmo princípio: nunca sobrescreva um PDF do usuário sem
confirmação (RF-09, CA-11).