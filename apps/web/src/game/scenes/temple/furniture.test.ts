import { describe, expect, it } from 'vitest'
import type { SceneFixture } from '../core/types'
import { drawTempleFurniture } from './furniture'

/** Records every colour filled and whether a glow gradient was made. */
function recordingContext() {
  const log = { fills: [] as string[], gradients: 0 }
  const ctx = {
    fillStyle: '',
    globalCompositeOperation: 'source-over',
    fillRect() {
      log.fills.push(String(ctx.fillStyle))
    },
    beginPath() {},
    arc() {},
    fill() {
      log.fills.push(String(ctx.fillStyle))
    },
    createRadialGradient() {
      log.gradients++
      return { addColorStop() {} }
    },
  }
  return { ctx: ctx as unknown as CanvasRenderingContext2D, log }
}

const fixture = (kind: string): SceneFixture => ({ id: kind, kind, x: 2, y: 2 })

describe('the machine-cult temple furniture', () => {
  it('draws every fixture in the signal palette, not the old earthy one', () => {
    for (const kind of ['altar', 'candle', 'idol', 'pew', 'brazier']) {
      const { ctx, log } = recordingContext()
      drawTempleFurniture(ctx, fixture(kind), 100)
      expect(log.fills.length, kind).toBeGreaterThan(0)
      expect(log.fills.some((c) => c.includes('95, 200, 240') || c === '#5fc8f0'), kind).toBe(true)
      for (const old of ['#c4b894', '#e0d0a0', '#ffaa30', '#ffe070', '#7a5230', '#bcae8e']) {
        expect(log.fills, `${kind} kept ${old}`).not.toContain(old)
      }
    }
  })

  it('glows around the beacon and the power core', () => {
    for (const kind of ['candle', 'brazier']) {
      const { ctx, log } = recordingContext()
      drawTempleFurniture(ctx, fixture(kind), 100)
      expect(log.gradients, kind).toBe(kind === 'brazier' ? 1 : 0)
    }
  })

  it('draws nothing for an unknown fixture', () => {
    const { ctx, log } = recordingContext()
    drawTempleFurniture(ctx, fixture('mystery'), 100)
    expect(log.fills).toEqual([])
  })
})
