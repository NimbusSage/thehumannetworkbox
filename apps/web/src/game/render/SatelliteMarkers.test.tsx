// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { SatelliteMarkers } from './SatelliteMarkers'
import type { WorldState } from '../../shared/types'
import type { MapCamera } from './camera-controls'
import { TILE } from '../model/palette'

beforeAll(() => vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true))
afterAll(() => vi.unstubAllGlobals())
const roots: Root[] = []

afterEach(() => {
  act(() => roots.splice(0).forEach((root) => root.unmount()))
  document.body.innerHTML = ''
})

describe('SatelliteMarkers', () => {
  function mount(world: WorldState) {
    const host = document.createElement('div')
    document.body.appendChild(host)
    const root = createRoot(host)
    roots.push(root)
    const cameraRef = { current: { x: 0, y: 0, zoom: 1 } as MapCamera }
    act(() =>
      root.render(<SatelliteMarkers world={world} cameraRef={cameraRef} viewport={{ w: 400, h: 300 }} />),
    )
    return host
  }

  const worldWith = (satellites: unknown) =>
    ({
      tick: 1200,
      grid: { width: 64, height: 64, origin_x: 0, origin_y: 0 },
      network_companies: { satellites },
    }) as unknown as WorldState

  it('draws one mark per satellite with kind and label text', () => {
    const host = mount(
      worldWith([
        {
          company_id: 'c1',
          company_name: 'NetOne',
          kind: 'satellite_uplink',
          label: 'Satellite uplink',
          angle_deg: 90,
          altitude_km: 800,
          coverage: 60,
          ground_x: 10,
          ground_y: 12,
        },
      ]),
    )
    const marks = [...host.querySelectorAll('.satellite-marker')]
    expect(marks).toHaveLength(1)
    expect(host.querySelectorAll('.satellite-coverage')).toHaveLength(1)
    expect(host.querySelectorAll('.satellite-sightline')).toHaveLength(1)
    expect(host.querySelector('.satellite-coverage')!.getAttribute('data-satellite-coverage')).toBe('satellite_uplink')
    expect(host.querySelector('.satellite-sightline')!.getAttribute('data-satellite-sightline')).toBe('satellite_uplink')
    expect(marks[0]!.getAttribute('data-satellite-kind')).toBe('satellite_uplink')
    expect(marks[0]!.getAttribute('title')).toContain('Satellite uplink')
    expect(marks[0]!.getAttribute('title')).toContain('800 km')
  })

  it('ring uses effective reach when rain cuts the sky link', () => {
    const frames: FrameRequestCallback[] = []
    vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
      frames.push(cb)
      return frames.length
    })
    const host = mount(
      worldWith([
        {
          company_id: 'c1',
          company_name: 'NetOne',
          kind: 'satellite_uplink',
          label: 'Satellite uplink',
          angle_deg: 90,
          altitude_km: 800,
          coverage: 60,
          effective_coverage: 30,
          ground_x: 10,
          ground_y: 12,
        },
      ]),
    )
    const first = frames[0]
    expect(first).toBeTypeOf('function')
    act(() => first!(0))
    const ring = host.querySelector('.satellite-coverage') as HTMLElement
    expect(ring.style.width).toBe(`${30 * TILE * 2}px`)
    const title = host.querySelector('.satellite-marker')!.getAttribute('title') ?? ''
    expect(title).toContain('reach 30')
    expect(title).toContain('clear reach 60')
    vi.unstubAllGlobals()
  })

  it('draws nothing when the sky list is empty', () => {
    const host = mount(worldWith([]))
    expect(host.querySelectorAll('.satellite-marker')).toHaveLength(0)
    const host2 = mount({ tick: 0, grid: { width: 8, height: 8 } } as unknown as WorldState)
    expect(host2.querySelectorAll('.satellite-marker')).toHaveLength(0)
  })
})
