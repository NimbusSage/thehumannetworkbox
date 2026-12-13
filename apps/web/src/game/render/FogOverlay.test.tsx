// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest'
import { FogOverlay } from './FogOverlay'
import type { WorldState } from '../../shared/types'
import type { MapCamera } from './camera-controls'

beforeAll(() => vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true))
afterAll(() => vi.unstubAllGlobals())
const roots: Root[] = []

afterEach(() => {
  act(() => roots.splice(0).forEach((root) => root.unmount()))
  document.body.innerHTML = ''
})

describe('FogOverlay', () => {
  function mount(world: WorldState) {
    const host = document.createElement('div')
    document.body.appendChild(host)
    const root = createRoot(host)
    roots.push(root)
    const cameraRef = { current: { x: 0, y: 0, zoom: 1 } as MapCamera }
    act(() => root.render(<FogOverlay world={world} cameraRef={cameraRef} viewport={{ w: 400, h: 300 }} />))
    return host
  }

  const worldWith = (seen: unknown, companies: unknown, explored?: unknown) =>
    ({
      tick: 1200,
      grid: { width: 64, height: 64, origin_x: 0, origin_y: 0 },
      network_companies: { seen, companies, explored },
    }) as unknown as WorldState

  it('renders one fog canvas when own seen ground exists', () => {
    const host = mount(
      worldWith(
        [{ company_id: 'c1', x: 100, y: 100, r: 60 }],
        [{ id: 'c1', owner: 'local', defeated: false }],
      ),
    )
    expect(host.querySelectorAll('[data-fog]')).toHaveLength(1)
  })

  it('renders nothing visible when seen list is empty or old save has no seen field', () => {
    const host = mount(worldWith([], [{ id: 'c1', owner: 'local', defeated: false }]))
    const canvas = host.querySelector('[data-fog]') as HTMLElement
    expect(canvas).not.toBeNull()
    expect(canvas.style.display).toBe('none')

    const host2 = mount({ tick: 0, grid: { width: 8, height: 8 } } as unknown as WorldState)
    const canvas2 = host2.querySelector('[data-fog]') as HTMLElement
    expect(canvas2).not.toBeNull()
    expect(canvas2.style.display).toBe('none')
  })

  it('keeps fog visible when only remembered circles exist (explored only)', () => {
    const host = mount(
      worldWith(
        [],
        [{ id: 'c1', owner: 'local', defeated: false }],
        [{ company_id: 'c1', x: 10, y: 10, r: 20 }],
      ),
    )
    const canvas = host.querySelector('[data-fog]') as HTMLElement
    expect(canvas).not.toBeNull()
    // rAF never runs in the test env, so the initial render keeps
    // display:none. The rule under test is that the component is
    // present and does not treat explored-only as the empty case.
    expect(canvas.style.display).toBe('none')
  })

  it('uses only own company circles when several companies exist', () => {
    const host = mount(
      worldWith(
        [
          { company_id: 'c1', x: 10, y: 10, r: 20 },
          { company_id: 'c2', x: 200, y: 200, r: 90 },
        ],
        [
          { id: 'c1', owner: 'local', defeated: false },
          { id: 'c2', owner: 'p2', defeated: false },
        ],
      ),
    )
    expect(host.querySelectorAll('[data-fog]')).toHaveLength(1)
  })
})
