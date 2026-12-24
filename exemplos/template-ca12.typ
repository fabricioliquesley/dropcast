// Template de exemplo para o aceite do CA-12. O visual difere de propósito do
// padrão: papel creme, faixa lateral, letra serifada e títulos em terracota.
// Usa só fontes que vêm com o Typst, para sair igual em qualquer máquina.
//
// Segue o contrato descrito no template padrão
// (crates/course-pdf/assets/template.typ).

#let terracota = rgb("#a63d1f")
#let verde = rgb("#1f4d45")
#let creme = rgb("#fbf6ec")
#let areia = rgb("#eadfc8")

#let parte(tipo: "lição", titulo: none, posicao: none, conteudo) = {
  // A cor da faixa mostra qual `tipo` o template recebeu.
  let cor = if tipo == "abertura" { verde } else { terracota }

  set document(title: titulo)
  set page(
    paper: "a4",
    margin: (left: 3.2cm, right: 2.2cm, top: 3cm, bottom: 2.4cm),
    fill: creme,
    background: place(left + top, rect(width: 1.2cm, height: 100%, fill: cor)),
    // A posição fica só no cabeçalho: o título da lição não é numerado.
    header: {
      set text(size: 9pt, fill: cor, tracking: 0.08em)
      if posicao == none { upper(tipo) } else { upper(tipo) + [ #posicao] }
      v(-0.5em)
      line(length: 100%, stroke: 0.6pt + cor)
    },
    footer: context {
      set text(size: 9pt, fill: cor)
      grid(
        columns: (1fr, auto),
        column-gutter: 1em,
        if titulo != none { emph(titulo) },
        counter(page).display("1 de 1", both: true),
      )
    },
  )
  set text(font: "Libertinus Serif", lang: "pt", region: "BR", size: 12pt)
  set par(justify: true, leading: 0.75em, spacing: 1.2em)
  set list(indent: 0.6em, marker: text(fill: cor, "■"))
  set enum(indent: 0.6em)

  show heading: set text(fill: cor)
  show heading: set block(above: 1.6em, below: 0.9em)
  show heading: set par(justify: false)
  show heading.where(level: 1): set text(size: 28pt)
  show heading.where(level: 1): set block(below: 1.3em)
  show heading.where(level: 2): set text(style: "italic")

  show link: it => underline(text(fill: cor, it))
  show raw: set text(font: "DejaVu Sans Mono")
  show raw.where(block: true): it => block(
    width: 100%, inset: 10pt, fill: areia, stroke: (left: 3pt + cor), it,
  )

  show figure.where(kind: table): set block(breakable: true)
  set table(
    inset: 7pt,
    stroke: (x: none, y: 0.6pt + cor),
    fill: (_, linha) => if linha == 0 { areia },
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
