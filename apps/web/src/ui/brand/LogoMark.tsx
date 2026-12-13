import { MARK_BG, MARK_COLORS, MARK_ROWS } from './mark'

/**
 * The project mark: a living network inside a box, drawn as crisp pixel
 * rectangles from the same 16×16 grid the favicon and app icons use.
 * See scripts/brand-icons.mjs for the source of truth and docs/BRAND.md
 * for the direction.
 */
export function LogoMark({ size = 18, title }: { size?: number; title?: string }) {
  const height = MARK_ROWS.length
  const width = MARK_ROWS[0]?.length ?? 16
  const rects = MARK_ROWS.flatMap((row, y) =>
    [...row].map((ch, x) => {
      const fill = MARK_COLORS[ch]
      return fill ? <rect key={`${x}-${y}`} x={x} y={y} width={1} height={1} fill={fill} /> : null
    }),
  )
  return (
    <svg
      className="logo-mark"
      width={size}
      height={Math.round((size * height) / width)}
      viewBox={`0 0 ${width} ${height}`}
      shapeRendering="crispEdges"
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      focusable="false"
    >
      {title ? <title>{title}</title> : null}
      <rect width={width} height={height} fill={MARK_BG} />
      {rects}
    </svg>
  )
}
