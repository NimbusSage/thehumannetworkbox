import type { WorldState } from '../../shared/types'

/**
 * Relations that share one map: allies, trade partners and merged networks
 * help each other see. Keep in step with the server's `SHARED_SIGHT`.
 */
const SHARED_SIGHT = new Set(['ally', 'trade_pact', 'merge'])

/**
 * The company ids whose sight circles the player shares: their own companies
 * plus every company tied to one of them by a friendly relation. The server
 * sends circles for this whole set, so the fog drawn here must use it too or
 * it would darken ground the server actually revealed.
 */
export function sharedSightCompanyIds(world: WorldState, player: string): Set<string> {
  const net = world.network_companies
  const own = new Set(
    (net?.companies ?? []).filter((c) => c.owner === player).map((c) => c.id),
  )
  const ids = new Set(own)
  // One hop only: an ally of an ally is not shared, so a coalition cannot
  // leak the map sideways (the server does the same).
  for (const rel of net?.relations ?? []) {
    if (!SHARED_SIGHT.has(rel.relation)) continue
    if (own.has(rel.a)) ids.add(rel.b)
    if (own.has(rel.b)) ids.add(rel.a)
  }
  return ids
}
