import { describe, expect, it } from 'vitest'
import type { WorldState } from '../../shared/types'
import { sharedSightCompanyIds } from './shared-sight'

const world = (companies: unknown[], relations: unknown[] = []) =>
  ({ network_companies: { companies, relations } }) as unknown as WorldState

describe('sharedSightCompanyIds', () => {
  it('adds allies, trade partners and merged networks, never rivals', () => {
    const ids = sharedSightCompanyIds(
      world(
        [
          { id: 'c1', owner: 'local' },
          { id: 'c2', owner: 'b' },
          { id: 'c3', owner: 'c' },
          { id: 'c4', owner: 'd' },
          { id: 'c6', owner: 'e' },
        ],
        [
          { a: 'c1', b: 'c2', relation: 'ally' },
          { a: 'c1', b: 'c3', relation: 'war' },
          { a: 'c4', b: 'c1', relation: 'merge' },
          { a: 'c1', b: 'c6', relation: 'trade_pact' },
          { a: 'c2', b: 'c3', relation: 'ally' },
        ],
      ),
      'local',
    )
    // c1 is the player's; c2, c4 and c6 are friendly with it. c3 is at war,
    // and c2's separate alliance with c3 does not pull c3 in.
    expect([...ids].sort()).toEqual(['c1', 'c2', 'c4', 'c6'])
  })

  it('is just the player when there is no company or no relations', () => {
    expect(sharedSightCompanyIds(world([]), 'local').size).toBe(0)
    expect(sharedSightCompanyIds(world([{ id: 'c1', owner: 'local' }]), 'local')).toEqual(new Set(['c1']))
    expect(
      sharedSightCompanyIds(world([{ id: 'c1', owner: 'other' }]), 'local').size,
    ).toBe(0)
  })
})
