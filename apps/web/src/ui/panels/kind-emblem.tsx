/**
 * Small pixel emblems for the six company kinds, in the same flat pixel
 * style as the map sprites. Each is a tiny character grid plus a colour
 * legend, drawn as crisp SVG rectangles so it stays sharp at any size.
 */

interface Emblem {
  colors: Record<string, string>
  rows: string[]
}

const EMBLEMS: Record<string, Emblem> = {
  isp: {
    colors: { b: '#7fd4ff', d: '#2f6f9e' },
    rows: [
      '....bb....',
      '...bbbb...',
      '..bb..bb..',
      '.bb.bb.bb.',
      '.b..bb..b.',
      '....bb....',
      '...bddb...',
      '....dd....',
      '...dddd...',
      '..dddddd..',
    ],
  },
  vendor: {
    colors: { g: '#9aa4ad', k: '#2c333a', y: '#ffd166' },
    rows: [
      '...gggg...',
      '..gkkkkg..',
      '.gk.yy.kg.',
      '.gk.yy.kg.',
      '..gkkkkg..',
      '...gggg...',
      '..g.g.g...',
      '..g.g.g...',
      '..........',
      '..........',
    ],
  },
  white_hat: {
    colors: { w: '#eef4f8', n: '#5fd18a' },
    rows: [
      '..wwwwww..',
      '.wwwwwwww.',
      '.wwwwwwww.',
      '.wwwwnwww.',
      '.wwwnnwww.',
      '.wwwnnwww.',
      '.wwnnnwww.',
      '.wwwwwwww.',
      '..wwwwww..',
      '...wwww...',
    ],
  },
  black_hat: {
    colors: { k: '#1e2430', p: '#b48cff', r: '#ff6b6b' },
    rows: [
      '...kkkk...',
      '..kkkkkk..',
      '..kk..kk..',
      '..k.pp.k..',
      '..kkkkkk..',
      '.kkkkkkkk.',
      '.kkrrrrkk.',
      '.kkkkkkkk.',
      '..kkkkkk..',
      '...kkkk...',
    ],
  },
  community_mesh: {
    colors: { c: '#6ff0d0' },
    rows: [
      '....cc....',
      '...c..c...',
      '..c....c..',
      '.c..cc..c.',
      'c..c..c..c',
      '.c..cc..c.',
      '..c....c..',
      '...c..c...',
      '....cc....',
      '..........',
    ],
  },
  regulator: {
    colors: { y: '#ffd166' },
    rows: [
      '...yyyy...',
      '...yyyy...',
      '..yyyyyy..',
      '...yyyy...',
      '...yyyy...',
      '.yyyyyyyy.',
      '.y..yy..y.',
      '.y..yy..y.',
      '....yy....',
      '...yyyy...',
    ],
  },
}

/** What each organisation believes a network is for (see docs/LORE.md). */
export const KIND_BELIEF: Record<string, string> = {
  isp: 'Reach is power: connect everyone, charge for it.',
  vendor: 'The network is what people hold.',
  white_hat: 'The network must be trustworthy.',
  black_hat: 'The network is a place to hide and exploit.',
  community_mesh: 'The network belongs to the people near it.',
  regulator: 'Someone must set the rules.',
}

export function KindEmblem({ kind, size = 14 }: { kind: string; size?: number }) {  const emblem = EMBLEMS[kind]
  if (!emblem) return null
  const h = emblem.rows.length
  const w = emblem.rows[0]?.length ?? 0
  return (
    <svg
      className="kind-emblem"
      width={size}
      height={size}
      viewBox={`0 0 ${w} ${h}`}
      shapeRendering="crispEdges"
      aria-hidden="true"
      focusable="false"
    >
      {emblem.rows.flatMap((row, y) =>
        [...row].map((ch, x) => {
          const fill = emblem.colors[ch]
          return fill ? <rect key={`${x}-${y}`} x={x} y={y} width={1} height={1} fill={fill} /> : null
        }),
      )}
    </svg>
  )
}
