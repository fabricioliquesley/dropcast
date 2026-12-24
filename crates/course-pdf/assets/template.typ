// Template padrão. Copie este arquivo para criar o seu e aponte `template` no
// config.toml para a cópia.
//
// CONTRATO: o template deve definir a função `parte`, chamada uma vez por parte:
//
//   tipo      "abertura" ou "lição"
//   titulo    texto original do Título 1 (string), ou none na abertura
//   posicao   número da lição no curso, a partir de 1, ou none na abertura
//   conteudo  o conteúdo da parte
//
// O título da lição JÁ ESTÁ em `conteudo`, como título de nível 1: estilize-o com
// `show heading.where(level: 1)`. Use `titulo` para cabeçalhos e metadados;
// escrevê-lo no corpo o deixaria duplicado.

#let destaque = rgb("#2f4b9b")
#let discreto = luma(110)

#let parte(tipo: "lição", titulo: none, posicao: none, conteudo) = {
  set document(title: titulo)
  set page(
    paper: "a4",
    margin: (x: 2.5cm, top: 2.5cm, bottom: 2.3cm),
    // A contagem de páginas recomeça a cada parte.
    footer: context {
      set text(size: 8.5pt, fill: discreto)
      grid(
        columns: (1fr, auto),
        column-gutter: 1em,
        if titulo != none { titulo },
        counter(page).display("1 / 1", both: true),
      )
    },
  )
  set text(lang: "pt", region: "BR", size: 11pt)
  set par(justify: true, leading: 0.7em, spacing: 1.1em)
  set list(indent: 0.6em)
  set enum(indent: 0.6em)

  show heading: set text(fill: destaque)
  show heading: set block(above: 1.6em, below: 0.9em)
  show heading: set par(justify: false)
  show heading.where(level: 1): it => {
    set text(size: if tipo == "abertura" { 26pt } else { 20pt })
    block(below: 1.2em, it)
    if tipo == "lição" {
      block(above: 0pt, below: 1.6em, line(length: 100%, stroke: 0.8pt + destaque))
    }
  }

  show link: set text(fill: destaque)
  show raw.where(block: true): it => block(
    width: 100%, inset: 9pt, radius: 3pt, fill: luma(245), it,
  )

  // Tabelas: cabeçalho destacado e quebra entre páginas quando não couberem.
  show figure.where(kind: table): set block(breakable: true)
  set table(
    inset: 7pt,
    stroke: 0.5pt + luma(200),
    fill: (_, linha) => if linha == 0 { rgb("#eef1fa") },
  )
  show table: set par(justify: false)

  // Imagens maiores que a área útil são reduzidas; o Word permite que vazem.
  show image: it => layout(area => {
    let tamanho = measure(it)
    let fator = calc.min(1, area.width / tamanho.width, area.height / tamanho.height)
    if fator < 1 { scale(fator * 100%, reflow: true, it) } else { it }
  })

  conteudo
}
