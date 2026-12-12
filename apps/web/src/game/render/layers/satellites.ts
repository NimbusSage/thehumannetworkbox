import { TILE } from '../../model/palette'
import type { DrawFrame } from './frame'

/**
 * Draws the sky fleet on the 2D fallback map (slice 7). Each satellite
 * is drawn as a small pixel body with two solar wings, offset from its
 * ground site by its ring angle. Deep-space relays stay fixed. The
 * ground position is the anchor; the offset is a visual stand-in only.
 * No game rule reads this position.
 */
export function draw_satellites(f: DrawFrame) {
  const { ctx, world, ox, oy, r0, r1, c0, c1 } = f
  const sats = world.network_companies?.satellites ?? []
  if (sats.length === 0) return
  const smoothing = ctx.imageSmoothingEnabled
  ctx.imageSmoothingEnabled = false
  for (const s of sats) {
    const gx = s.ground_x ?? 0
    const gy = s.ground_y ?? 0
    if (gx - ox < c0 - 10 || gx - ox > c1 + 10 || gy - oy < r0 - 10 || gy - oy > r1 + 10) continue
    const rad = ((s.angle_deg % 360) * Math.PI) / 180
    const reach = Math.max(2, Math.min(6, Math.round((s.coverage ?? 0) / 24)))
    const dx = Math.round(Math.cos(rad) * reach)
    const dy = Math.round(Math.sin(rad) * reach * 0.5) - 3
    const px = (gx - ox + dx) * TILE + TILE / 2
    const py = (gy - oy + dy) * TILE + TILE / 2
    const body = s.kind === 'deep_space_relay' ? '#f2c84b' : s.kind === 'orbital_relay' ? '#9fd8ff' : '#e8f4ff'
    ctx.fillStyle = 'rgba(0,0,0,0.35)'
    ctx.fillRect(Math.round(px - 5), Math.round(py - 1), 10, 2)
    ctx.fillStyle = '#3a6ea5'
    ctx.fillRect(Math.round(px - 9), Math.round(py - 2), 6, 3)
    ctx.fillRect(Math.round(px + 3), Math.round(py - 2), 6, 3)
    ctx.fillStyle = body
    ctx.fillRect(Math.round(px - 3), Math.round(py - 3), 6, 5)
    ctx.fillStyle = '#ffffff'
    ctx.fillRect(Math.round(px - 1), Math.round(py - 4), 2, 1)
  }
  ctx.imageSmoothingEnabled = smoothing
}
