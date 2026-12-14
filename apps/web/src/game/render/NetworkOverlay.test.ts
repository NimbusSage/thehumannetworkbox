import { describe, expect, it } from 'vitest'
import type { WorldState } from '../../shared/types'
import { coverageRings, routeLines, servedTowns } from './NetworkOverlay'

const world = (towns: unknown[], routes: unknown[]) =>
  ({ towns, network_companies: { routes } }) as unknown as WorldState

describe('routeLines', () => {
  it('turns packet routes into town-centre links', () => {
    const lines = routeLines(
      world(
        [
          { id: 1, center: [10, 20] },
          { id: 2, center: [30, 40] },
        ],
        [{ a_town: 1, b_town: 2, bandwidth: 50 }],
      ),
    )
    expect(lines).toEqual([{ ax: 10, ay: 20, bx: 30, by: 40, bandwidth: 50 }])
  })

  it('skips a route whose town has gone', () => {
    const lines = routeLines(
      world([{ id: 1, center: [10, 20] }], [{ a_town: 1, b_town: 99, bandwidth: 5 }]),
    )
    expect(lines).toEqual([])
  })

  it('is empty without routes or towns', () => {
    expect(routeLines(world([], []))).toEqual([])
  })
})

describe('servedTowns', () => {
  const netWorld = (companies: unknown[], seen: unknown[]) =>
    ({ network_companies: { companies, seen } }) as unknown as WorldState
  const companies = [
    { id: 'c1', owner: 'local', kind: 'isp', defeated: false },
    { id: 'c2', owner: 'p2', kind: 'vendor', defeated: false },
    { id: 'c3', owner: 'p3', kind: 'black_hat', defeated: true },
  ]
  const seen = [
    { company_id: 'c1', x: 10, y: 20, r: 6 },
    { company_id: 'c2', x: 1, y: 2, r: 6 },
    { company_id: 'c1', x: 5, y: 5, r: 60 },
    { company_id: 'c3', x: 9, y: 9, r: 6 },
  ]

  it('keeps only your own served-town circles, with your kind', () => {
    expect(servedTowns(netWorld(companies, seen), 'local')).toEqual([
      { x: 10, y: 20, kind: 'isp' },
    ])
    expect(servedTowns(netWorld(companies, seen), 'p2')).toEqual([
      { x: 1, y: 2, kind: 'vendor' },
    ])
  })

  it('ignores defeated companies and players with none', () => {
    expect(servedTowns(netWorld(companies, seen), 'p3')).toEqual([])
    expect(servedTowns(netWorld(companies, seen), 'nobody')).toEqual([])
  })
})

describe('coverageRings', () => {
  const netWorld = (companies: unknown[], buildings: unknown[], sites: unknown[]) =>
    ({ network_companies: { companies, buildings }, network_sites: sites }) as unknown as WorldState

  it('rings each of your sites at its kind range plus upgrade levels', () => {
    const rings = coverageRings(
      netWorld(
        [{ id: 'c1', owner: 'local', defeated: false }],
        [
          { slug: 'tower', range: 18 },
          { slug: 'radio_tower', range: 26 },
        ],
        [
          { company_id: 'c1', kind: 'tower', x: 5, y: 6, level: 1, building_id: 1, next_cost: 0, damage: 0 },
          { company_id: 'c1', kind: 'radio_tower', x: 9, y: 9, level: 0, building_id: 2, next_cost: 0, damage: 0 },
          { company_id: 'c2', kind: 'tower', x: 1, y: 1, level: 0, building_id: 3, next_cost: 0, damage: 0 },
        ],
      ),
      'local',
    )
    expect(rings).toEqual([
      { x: 5, y: 6, range: 23 },
      { x: 9, y: 9, range: 26 },
    ])
  })

  it('is empty without a company, and drops a kind with no range', () => {
    expect(coverageRings(netWorld([], [], []), 'local')).toEqual([])
    expect(
      coverageRings(
        netWorld([{ id: 'c1', owner: 'local', defeated: false }], [], [
          { company_id: 'c1', kind: 'mystery', x: 1, y: 1, level: 0, building_id: 1, next_cost: 0, damage: 0 },
        ]),
        'local',
      ),
    ).toEqual([])
  })
})
