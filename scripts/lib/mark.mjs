// The project mark, shared by every brand asset (icons, cover, in-app).

// The mark: a living network inside a box.
//   #  box frame        +  box highlight
//   l  link             d  deep link (the cable that dips below)
//   c  cyan node        t  teal node
//   g  gold node (a person)
export const MARK = [
  '................',
  '...##########...',
  '..#++++++++++#..',
  '..#+........+#..',
  '..#+..c....t+#..',
  '..#+...l..l.+#..',
  '..#+....l...+#..',
  '..#+....g...+#..',
  '..#+....l...+#..',
  '..#+...l..l.+#..',
  '..#+..c....c+#..',
  '..#+........+#..',
  '..#++++++++++#..',
  '...##########...',
  '................',
  '................',
]

// Every row must be the full width, so a slipped row is caught here.
for (const [y, row] of MARK.entries()) {
  if (row.length !== 16) throw new Error(`mark row ${y} is ${row.length} wide, not 16`)
}

export const COLORS = {
  ' ': null,
  '.': null,
  '#': '#24354d',
  '+': '#33507a',
  l: '#2b6a9c',
  d: '#1f4a6e',
  c: '#7fd4ff',
  t: '#6ff0d0',
  g: '#ffd166',
}
export const BG = '#0d1424'
