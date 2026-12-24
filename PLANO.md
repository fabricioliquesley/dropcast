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
- Renomear o app (File Peek → nome final) e ajustar bundle msi/nsis.
