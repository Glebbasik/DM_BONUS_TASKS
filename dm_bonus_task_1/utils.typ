// Таблицы с горизонтальными линиями, как в предыдущих работах.
#let tab(head, ..cells, cols: none, size: 10.5pt, gap: 2.5pt, layout: center) = {
  let widths = if cols == none { head.len() } else { cols }
  align(center, block(breakable: false, above: 0.55em, below: 0.55em, {
    set text(size: size)
    table(
      columns: widths, align: layout, inset: (x, y) => (
        x: 6pt, top: gap,
        bottom: gap + if y == 0 or y == cells.pos().len() / head.len() { 1.6pt } else { 0pt },
      ),
      stroke: none,
      table.hline(stroke: 1pt),
      table.header(..head.map(item => strong(item))),
      table.hline(stroke: 0.55pt),
      ..cells.pos(),
      table.hline(stroke: 1pt),
    )
  }))
}

