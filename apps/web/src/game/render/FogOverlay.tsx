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

// Four tiles per fog cell: half the old edge error at the fog boundary,
// still cheap because the mask is only rebuilt when the frame changes.
const CELL = 4
const PAD = 2

function ownCompanyId(world: WorldState, player: string): string | null {
  const mine = world.network_companies?.companies.find((c) => c.owner === player && !c.defeated)
  return mine?.id ?? null
}

function buildMask(
  seen: { x: number; y: number; r: number }[],
  explored: { x: number; y: number; r: number }[],
  width: number,
  height: number,
  ox: number,
  oy: number,
): Uint8Array {
  const mask = new Uint8Array(width * height).fill(2)
  const fill = (list: { x: number; y: number; r: number }[], value: number) => {
    for (const s of list) {
      const r = Math.max(0, Math.floor(s.r))
      // Circles are world tiles; cells start at the grid origin.
      const lx = s.x - ox
      const ly = s.y - oy
      const x0 = Math.max(0, Math.floor(lx / CELL) - Math.ceil(r / CELL) - PAD)
      const x1 = Math.min(width - 1, Math.ceil(lx / CELL) + Math.ceil(r / CELL) + PAD)
      const y0 = Math.max(0, Math.floor(ly / CELL) - Math.ceil(r / CELL) - PAD)
      const y1 = Math.min(height - 1, Math.ceil(ly / CELL) + Math.ceil(r / CELL) + PAD)
      for (let cy = y0; cy <= y1; cy++) {
        for (let cx = x0; cx <= x1; cx++) {
          const dx = cx * CELL + CELL / 2 - lx
          const dy = cy * CELL + CELL / 2 - ly
          if (dx * dx + dy * dy <= r * r) mask[cy * width + cx] = value
        }
      }
    }
  }
  fill(explored, 1)
  fill(seen, 0)
  return mask
}

export function FogOverlay({ world, cameraRef, viewport }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null)
  const latest = useRef({ world, viewport })
  latest.current = { world, viewport }
  // The mask is expensive and the fog only changes on a new world frame,
  // so keep the last offscreen canvas and its signature. At 60 fps most
  // frames just blit it again.
  const cache = useRef<{ sig: string; off: HTMLCanvasElement | null }>({ sig: '', off: null })
  // The room session only changes on a reload, so read it once.
  const player = useRef(readRoomSession()?.player ?? 'local').current

  useEffect(() => {
    let frame = 0
    const draw = () => {
      const { world: w, viewport: view } = latest.current
      const canvas = canvasRef.current
      if (canvas && view.w > 0 && view.h > 0) {
        const mineId = ownCompanyId(w, player)
        const seenAll = w.network_companies?.seen ?? []
        const exploredAll = w.network_companies?.explored ?? []
        const seen = mineId ? seenAll.filter((s) => s.company_id === mineId) : []
        const explored = mineId ? exploredAll.filter((s) => s.company_id === mineId) : []
        const width = Math.ceil(w.grid.width / CELL)
        const height = Math.ceil(w.grid.height / CELL)
        if ((seen.length === 0 && explored.length === 0) || width <= 0 || height <= 0) {
          canvas.style.display = 'none'
        } else {
          canvas.style.display = ''
          if (canvas.width !== view.w) canvas.width = view.w
          if (canvas.height !== view.h) canvas.height = view.h
          const sig = `${mineId}:${w.tick}:${seen.length}:${explored.length}:${width}x${height}`
          if (sig !== cache.current.sig || !cache.current.off) {
            const mask = buildMask(seen, explored, width, height, w.grid.origin_x ?? 0, w.grid.origin_y ?? 0)
            const off = document.createElement('canvas')
            off.width = width
            off.height = height
            const octx = off.getContext('2d')
            if (!octx) {
              frame = requestAnimationFrame(draw)
              return
            }
            const img = octx.createImageData(width, height)
            for (let i = 0; i < width * height; i++) {
              const v = mask[i]
              if (v === 2) {
                const p = i * 4
                img.data[p] = 8
                img.data[p + 1] = 10
                img.data[p + 2] = 16
                img.data[p + 3] = 168
              } else if (v === 1) {
                const p = i * 4
                img.data[p] = 8
                img.data[p + 1] = 10
                img.data[p + 2] = 16
                img.data[p + 3] = 84
              }
            }
            octx.putImageData(img, 0, 0)
            cache.current = { sig, off }
          }
          const off = cache.current.off
          const ctx = canvas.getContext('2d')
          if (off && ctx) {
            ctx.clearRect(0, 0, view.w, view.h)
            ctx.imageSmoothingEnabled = false
            const ox = w.grid.origin_x ?? 0
            const oy = w.grid.origin_y ?? 0
            const cam = cameraRef.current
            const topLeft = markerScreenPoint([ox, oy], { x: ox, y: oy }, cam, view)
            const scale = TILE * cam.zoom
            ctx.drawImage(off, topLeft.x, topLeft.y, width * CELL * scale, height * CELL * scale)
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
      data-fog="1"
      aria-hidden="true"
      style={{
        position: 'absolute',
        inset: 0,
        zIndex: 5,
        pointerEvents: 'none',
        display: 'none',
      }}
    />
  )
}
