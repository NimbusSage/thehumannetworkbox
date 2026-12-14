import type { SceneFixture } from '../core/types'
import { TILE_PX } from '../shared/room-constants'

// The machine-cult interior: the old altar and candles become a signal
// console, beacons, an oracle core, terminal rows and power cores. The
// fixture kinds stay the same (the scene builder names them), only the
// drawing changes.

const CHASSIS = '#0b1220'
const PANEL = '#1c2a40'
const EDGE = '#3a5578'
const SCREEN = '#0e2a36'
const SIGNAL = '#5fc8f0'
const SIGNAL_HOT = '#bff3ff'
const MINT = '#6ff0d0'

function drawAltar(ctx: CanvasRenderingContext2D, x: number, y: number, t: number) {
  const w = TILE_PX * 3
  const h = TILE_PX * 2
  // Chassis, brushed panel, lit top edge.
  ctx.fillStyle = CHASSIS
  ctx.fillRect(x, y, w, h)
  ctx.fillStyle = PANEL
  ctx.fillRect(x + 1, y + 1, w - 2, h - 4)
  ctx.fillStyle = EDGE
  ctx.fillRect(x + 1, y + 1, w - 2, 2)
  // The main readout.
  ctx.fillStyle = SCREEN
  ctx.fillRect(x + 6, y + 6, w - 12, 8)
  const sweep = (Math.sin(t * 0.01 + x) + 1) / 2
  ctx.fillStyle = SIGNAL
  ctx.fillRect(x + 8, y + 8, Math.round((w - 20) * (0.35 + sweep * 0.4)), 2)
  ctx.fillStyle = MINT
  ctx.fillRect(x + 8, y + 11, Math.round((w - 26) * 0.4), 1)
  // A row of indicator lights.
  for (let i = 0; i < 6; i++) {
    ctx.fillStyle = i % 3 === 0 ? MINT : SIGNAL
    ctx.fillRect(x + 6 + i * 6, y + 17, 2, 2)
  }
  // Plinth.
  ctx.fillStyle = CHASSIS
  ctx.fillRect(x + 1, y + h - 3, w - 2, 3)
}

function drawCandle(ctx: CanvasRenderingContext2D, x: number, y: number, t: number) {
  // A beacon: a pedestal with a pulsing antenna tip.
  ctx.fillStyle = CHASSIS
  ctx.fillRect(x + 6, y + 11, 6, 3)
  ctx.fillStyle = PANEL
  ctx.fillRect(x + 7, y + 6, 4, 5)
  ctx.fillStyle = EDGE
  ctx.fillRect(x + 8, y + 2, 2, 5)
  const pulse = Math.sin(t * 0.012 + x) * 0.5 + 0.5
  ctx.fillStyle = SIGNAL
  ctx.fillRect(x + 7, y + 1, 4, 2)
  ctx.fillStyle = SIGNAL_HOT
  ctx.fillRect(x + 8, y, 2, 2)
  ctx.globalCompositeOperation = 'lighter'
  ctx.fillStyle = `rgba(95, 200, 240, ${0.1 + pulse * 0.16})`
  ctx.beginPath()
  ctx.arc(x + 9, y + 3, 8 + pulse * 2, 0, Math.PI * 2)
  ctx.fill()
  ctx.globalCompositeOperation = 'source-over'
}

function drawIdol(ctx: CanvasRenderingContext2D, x: number, y: number) {
  // The oracle core: a machine totem with one lit eye.
  ctx.fillStyle = CHASSIS
  ctx.fillRect(x + 4, y + 15, 8, 2)
  ctx.fillStyle = '#16233a'
  ctx.fillRect(x + 5, y + 3, 6, 13)
  ctx.fillStyle = '#2c4664'
  ctx.fillRect(x + 6, y + 3, 4, 12)
  ctx.fillStyle = '#08111c'
  ctx.fillRect(x + 6, y + 4, 4, 6)
  ctx.fillStyle = SIGNAL
  ctx.fillRect(x + 7, y + 8, 2, 2)
  ctx.fillStyle = MINT
  ctx.fillRect(x + 8, y + 1, 1, 2)
  ctx.fillStyle = SCREEN
  ctx.fillRect(x + 6, y + 12, 4, 1)
}

function drawPew(ctx: CanvasRenderingContext2D, x: number, y: number) {
  // A terminal row: a bench with a strip of little screens.
  const w = TILE_PX * 3
  ctx.fillStyle = CHASSIS
  ctx.fillRect(x, y + 6, w, 8)
  ctx.fillStyle = PANEL
  ctx.fillRect(x + 1, y + 7, w - 2, 4)
  ctx.fillStyle = SCREEN
  ctx.fillRect(x + 1, y + 4, w - 2, 3)
  for (let i = 0; i < 5; i++) {
    ctx.fillStyle = i % 2 ? SIGNAL : MINT
    ctx.fillRect(x + 4 + i * 9, y + 5, 2, 1)
  }
  ctx.fillStyle = CHASSIS
  ctx.fillRect(x + 4, y + 14, 2, 3)
  ctx.fillRect(x + w - 6, y + 14, 2, 3)
}

function drawBrazier(ctx: CanvasRenderingContext2D, x: number, y: number, t: number) {
  // A power core: a glowing cell on a stand.
  ctx.fillStyle = CHASSIS
  ctx.fillRect(x + 4, y + 12, 8, 3)
  ctx.fillStyle = PANEL
  ctx.fillRect(x + 3, y + 6, 10, 7)
  const flick = (Math.sin(t * 0.014 + x) + 1) / 2
  ctx.fillStyle = SCREEN
  ctx.fillRect(x + 5, y + 7, 6, 5)
  ctx.fillStyle = SIGNAL
  ctx.fillRect(x + 6, y + 8, 4, 3)
  ctx.fillStyle = SIGNAL_HOT
  ctx.fillRect(x + 7, y + 8 - Math.round(flick), 2, 2)
  ctx.globalCompositeOperation = 'lighter'
  const glow = ctx.createRadialGradient(x + 8, y + 8, 0, x + 8, y + 8, 30)
  glow.addColorStop(0, 'rgba(95, 200, 240, 0.35)')
  glow.addColorStop(1, 'rgba(95, 200, 240, 0)')
  ctx.fillStyle = glow
  ctx.fillRect(x - 16, y - 16, 48, 48)
  ctx.globalCompositeOperation = 'source-over'
}

export function drawTempleFurniture(ctx: CanvasRenderingContext2D, f: SceneFixture, t: number) {
  const x = f.x * TILE_PX
  const y = f.y * TILE_PX
  switch (f.kind) {
    case 'altar':
      drawAltar(ctx, x, y, t)
      break
    case 'candle':
      drawCandle(ctx, x, y, t)
      break
    case 'idol':
      drawIdol(ctx, x, y)
      break
    case 'pew':
      drawPew(ctx, x, y)
      break
    case 'brazier':
      drawBrazier(ctx, x, y, t)
      break
  }
}
