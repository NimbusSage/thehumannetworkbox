import { useEffect, useRef } from 'react'
import type { WorldState } from '../../shared/types'
import type { MapCamera, MapSize } from './camera-controls'
import { markerScreenPoint } from './fallen-marker-position'
import { readRoomSession } from '../../simulation/room'
import { TILE } from '../model/palette'

interface Props {
  world: WorldState
  cameraRef: { current: MapCamera }
  viewport: MapSize
}

/** Town-centre pairs of every packet route, skipping routes whose towns are gone. */
export function routeLines(world: WorldState): Array<{
  ax: number
  ay: number
  bx: number
  by: number
  bandwidth: number
}> {
  const towns = new Map((world.towns ?? []).map((t) => [t.id, t]))
  const out = []
  for (const route of world.network_companies?.routes ?? []) {
    const a = towns.get(route.a_town)
    const b = towns.get(route.b_town)
    if (!a || !b) continue
    out.push({
      ax: a.center[0],
      ay: a.center[1],
      bx: b.center[0],
      by: b.center[1],
      bandwidth: route.bandwidth,
    })
  }
  return out
}

/**
 * Towns your own network serves right now: the sim marks each served town
 * with a small seen circle (radius 6) owned by the serving company.
 */
export function servedTowns(
  world: WorldState,
  player: string,
): Array<{ x: number; y: number; kind: string }> {
  const companies = world.network_companies?.companies ?? []
  const mine = new Set(
    companies.filter((c) => c.owner === player && !c.defeated).map((c) => c.id),
  )
  if (mine.size === 0) return []
  const kindOf = new Map(companies.map((c) => [c.id, c.kind]))
  return (world.network_companies?.seen ?? [])
    .filter((s) => s.r === 6 && mine.has(s.company_id))
    .map((s) => ({ x: s.x, y: s.y, kind: kindOf.get(s.company_id) ?? 'isp' }))
}

/**
 * One ring per network site you run: its centre and reach. The reach is the
 * catalog range for that kind plus the site's upgrade levels (the exact
 * figure also carries infrastructure and weather, which are not in this
 * frame); it is for planning where to build, not a game rule.
 */
export function coverageRings(
  world: WorldState,
  player: string,
): Array<{ x: number; y: number; range: number }> {
  const net = world.network_companies
  const mine = (net?.companies ?? []).find((c) => c.owner === player && !c.defeated)
  if (!mine) return []
  const rangeOf = new Map((net?.buildings ?? []).map((b) => [b.slug, b.range ?? 0]))
  return (world.network_sites ?? [])
    .filter((s) => s.company_id === mine.id)
    .map((s) => ({ x: s.x, y: s.y, range: (rangeOf.get(s.kind) ?? 0) + 5 * s.level }))
    .filter((ring) => ring.range > 0)
}

/** A signal radiating from a mast: the badge over a served town. */
function drawSignal(ctx: CanvasRenderingContext2D, x: number, y: number, color: string) {
  ctx.fillStyle = 'rgba(8, 12, 20, 0.55)'
  ctx.fillRect(x - 4, y - 8, 9, 9)
  ctx.fillStyle = color
  // mast
  ctx.fillRect(x, y - 4, 1, 4)
  // waves, widening upward
  ctx.fillRect(x - 1, y - 5, 1, 1)
  ctx.fillRect(x + 1, y - 5, 1, 1)
  ctx.fillRect(x - 2, y - 6, 1, 1)
  ctx.fillRect(x + 2, y - 6, 1, 1)
  ctx.fillRect(x - 3, y - 7, 1, 1)
  ctx.fillRect(x + 3, y - 7, 1, 1)
}

const KIND_COLOR: Record<string, string> = {
  isp: '#7fd4ff',
  vendor: '#ffd166',
  white_hat: '#5fd18a',
  black_hat: '#b48cff',
  community_mesh: '#6ff0d0',
  regulator: '#ffd166',
}

/**
 * The network drawn on the world: one glowing link between the towns of
 * every packet route (allied, traded or merged companies), with a small
 * packet moving along it, and a signal badge over every town your own
 * network serves. Purely visual - no game rule reads it - and it sits
 * *under* the fog, so ground you cannot see stays hidden.
 */
export function NetworkOverlay({ world, cameraRef, viewport }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const latest = useRef({ world, viewport })
  latest.current = { world, viewport }
  // The room session changes only on reload; read it once.
  const player = useRef(readRoomSession()?.player ?? 'local').current

  useEffect(() => {
    let frame = 0
    const draw = () => {
      const { world: w, viewport: view } = latest.current
      const canvas = canvasRef.current
      const camera = cameraRef.current
      if (canvas && camera && view.w > 0 && view.h > 0) {
        if (canvas.width !== view.w) canvas.width = view.w
        if (canvas.height !== view.h) canvas.height = view.h
        const ctx = canvas.getContext('2d')
        if (ctx) {
          ctx.clearRect(0, 0, view.w, view.h)
          const ox = w.grid.origin_x ?? 0
          const oy = w.grid.origin_y ?? 0
          const origin = { x: ox, y: oy }
          const links = routeLines(w)
          const now = performance.now()
          links.forEach((link, i) => {
            const pa = markerScreenPoint([link.ax, link.ay], origin, camera, view)
            const pb = markerScreenPoint([link.bx, link.by], origin, camera, view)
            if (
              (pa.x < 0 && pb.x < 0) ||
              (pa.x > view.w && pb.x > view.w) ||
              (pa.y < 0 && pb.y < 0) ||
              (pa.y > view.h && pb.y > view.h)
            )
              return
            const strength = Math.min(1, link.bandwidth / 120)
            ctx.strokeStyle = `rgba(74, 150, 210, ${0.25 + strength * 0.45})`
            ctx.lineWidth = 1 + Math.round(strength * 2)
            ctx.setLineDash([3, 5])
            ctx.lineDashOffset = -now / 90
            ctx.beginPath()
            ctx.moveTo(pa.x, pa.y)
            ctx.lineTo(pb.x, pb.y)
            ctx.stroke()
            // A packet travelling the link.
            const t = ((now / 1600 + i * 0.37) % 1)
            const px = pa.x + (pb.x - pa.x) * t
            const py = pa.y + (pb.y - pa.y) * t
            ctx.setLineDash([])
            ctx.fillStyle = '#6ff0d0'
            ctx.fillRect(Math.round(px) - 1, Math.round(py) - 1, 3, 3)
            // Endpoint nodes.
            ctx.fillStyle = '#7fd4ff'
            ctx.fillRect(Math.round(pa.x) - 1, Math.round(pa.y) - 1, 2, 2)
            ctx.fillRect(Math.round(pb.x) - 1, Math.round(pb.y) - 1, 2, 2)
          })
          ctx.setLineDash([])
          // Reach rings around your own sites, under the fog.
          ctx.strokeStyle = 'rgba(127, 212, 255, 0.22)'
          ctx.lineWidth = 1
          ctx.setLineDash([2, 6])
          for (const ring of coverageRings(w, player).slice(0, 24)) {
            const p = markerScreenPoint([ring.x, ring.y], origin, camera, view)
            const radius = ring.range * TILE * camera.zoom
            if (p.x + radius < 0 || p.x - radius > view.w || p.y + radius < 0 || p.y - radius > view.h)
              continue
            ctx.beginPath()
            ctx.arc(p.x, p.y, radius, 0, Math.PI * 2)
            ctx.stroke()
          }
          ctx.setLineDash([])
          // Signal badges over the towns your own network serves.
          for (const town of servedTowns(w, player)) {
            const p = markerScreenPoint([town.x, town.y], origin, camera, view)
            if (p.x < -8 || p.x > view.w + 8 || p.y < -8 || p.y > view.h + 8) continue
            drawSignal(ctx, Math.round(p.x), Math.round(p.y), KIND_COLOR[town.kind] ?? '#7fd4ff')
          }
        }
      }
      frame = requestAnimationFrame(draw)
    }
    frame = requestAnimationFrame(draw)
    return () => cancelAnimationFrame(frame)
  }, [cameraRef])

  return (
    <canvas
      ref={canvasRef}
      data-network-links="1"
      aria-hidden="true"
      style={{
        position: 'absolute',
        inset: 0,
        zIndex: 4,
        pointerEvents: 'none',
      }}
    />
  )
}
