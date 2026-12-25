#set page(
  paper: "a4",
  margin: (left: 2cm, right: 2cm, top: 2cm, bottom: 2.3cm),
  numbering: "1",
)

#set text(
  font: ("PT Serif", "Libertinus Serif"),
  size: 11pt,
  lang: "ru",
)

#set par(
  justify: true,
  leading: 0.65em,
)

#show heading.where(level: 1): it => block(sticky: true, spacing: 1.4em, below: 0.8em)[
  #text(size: 14pt, weight: "bold", fill: rgb("#1a2b49"), it.body)
]

#show heading.where(level: 2): it => block(sticky: true, spacing: 1em, below: 0.5em)[
  #text(size: 12pt, weight: "bold", fill: rgb("#243b61"), it.body)
]

#show heading.where(level: 3): it => block(sticky: true, spacing: 0.9em, below: 0.5em)[
  #text(size: 11pt, weight: "bold", fill: rgb("#2d4a77"), it.body)
]

// Титульный заголовок работы
#align(center)[
  #text(size: 16pt, weight: "bold")[Дискретная математика: Бонусы к ДЗ №4] \
  #v(2mm)
  #text(size: 13pt)[Тема: Логика, схемы и коды] \
  #v(3mm)
  #text(size: 11.5pt)[Барышников Глеб, M3106]
]

#v(1mm)
#line(length: 100%, stroke: 0.6pt + luma(120))
#v(4mm)

#text(size: 10pt)[В сборник вошли решения бонусов B и C.]

#include "tasks/task_b.typ"
#pagebreak(weak: true)
#include "tasks/task_c.typ"
