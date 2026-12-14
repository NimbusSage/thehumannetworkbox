import { useState } from 'react'
import type { WorldState } from '../../shared/types'
import { Modal } from './Modal'
import { KIND_BELIEF, KindEmblem } from '../brand/kind-emblem'
import { t, type MessageKey } from '../../i18n'

/**
 * The field guide: the world's organisations, bonds, infrastructure and the
 * rules of growing a network, all read from the live frame. It is the game's
 * own manual, in the game's voice.
 */

const TABS = [
  ['orgs', 'Organisations'],
  ['bonds', 'Bonds'],
  ['infra', 'Infrastructure'],
  ['cults', 'Signal cults'],
  ['rules', 'How to grow'],
] as const
type Tab = (typeof TABS)[number][0]

/** A religion kind's short name, in the player's language when known. */
const CULT_KEYS: Record<string, MessageKey> = {
  animism: 'model.words.religion.animism',
  polytheism: 'model.words.religion.polytheism',
  monotheism: 'model.words.religion.monotheism',
  philosophical: 'model.words.religion.philosophical',
  secular: 'model.words.religion.secular',
}

function cultWord(kind: string): string {
  const key = CULT_KEYS[kind]
  return key ? t(key) : kind.replace(/_/g, ' ')
}

export function CodexModal({ world, onClose }: { world: WorldState | null; onClose: () => void }) {
  const [tab, setTab] = useState<Tab>('orgs')
  const net = world?.network_companies
  const kinds = net?.kinds ?? []
  const bonds = net?.relation_kinds ?? []
  const buildings = [...(net?.buildings ?? [])].sort(
    (a, b) => (a.unlock_sites ?? 0) - (b.unlock_sites ?? 0) || (a.cost ?? 0) - (b.cost ?? 0),
  )

  return (
    <Modal open onClose={onClose} title="Field guide" className="network-modal codex-modal">
      <div className="network-row codex-tabs">
        {TABS.map(([id, label]) => (
          <button
            key={id}
            type="button"
            className={tab === id ? 'active' : ''}
            aria-pressed={tab === id}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>
      <hr className="network-hr" />

      {tab === 'orgs' ? (
        <div className="codex-grid">
          {kinds.map((k) => (
            <article key={k.slug} className="codex-card">
              <h4>
                <KindEmblem kind={k.slug} size={16} /> {k.label}
              </h4>
              {KIND_BELIEF[k.slug] ? <p className="codex-belief">“{KIND_BELIEF[k.slug]}”</p> : null}
              <p>{k.blurb}</p>
              {k.strength ? (
                <p>
                  <b>Strong:</b> {k.strength}
                </p>
              ) : null}
              {k.weakness ? (
                <p>
                  <b>Weak:</b> {k.weakness}
                </p>
              ) : null}
            </article>
          ))}
          {kinds.length === 0 ? <p>No organisations yet.</p> : null}
        </div>
      ) : null}

      {tab === 'bonds' ? (
        <>
          <ul className="network-log codex-bonds">
            {bonds.map((r) => (
              <li key={r.slug}>
                <b>{r.label}</b>
                {r.needs_agreement ? ' · both sides must agree' : ' · one side may declare it'}
                {r.allows_hostility ? ' · attacks are legal' : ' · attacks are refused'}
              </li>
            ))}
          </ul>
          <p className="network-note">
            <b>Merge</b> is the top of the ladder: both sides agree, each may command and build for the
            other's company, coverage and power are shared, and neither can attack the other. Breaking
            it costs 70 trust.
          </p>
        </>
      ) : null}

      {tab === 'infra' ? (
        <ul className="network-log codex-infra">
          {buildings.map((b) => (
            <li key={b.slug}>
              <b>{b.label}</b>
              {(b.unlock_sites ?? 0) > 0 ? ` · unlocks at ${b.unlock_sites} sites` : ''}
              <br />
              cost {b.cost} · {(b.power_use ?? 0) < 0 ? `supplies ${-(b.power_use ?? 0)} power` : `uses ${b.power_use ?? 0} power`}{' '}
              · bandwidth {b.bandwidth} · range {b.range} tiles
            </li>
          ))}
        </ul>
      ) : null}

      {tab === 'cults' ? (
        <>
          <p className="network-note">
            The people do not stop believing when the network arrives: they start believing in it.
            Temples become consoles, prayers become signals, and the old pantheons collapse into a few
            strange creeds. Answer a cult's signal and its devotion deepens; ignore it and it drifts.
          </p>
          {(world?.religions ?? []).length === 0 ? (
            <p>No signal cults yet. They form on their own as tribes settle and wonder.</p>
          ) : (
            <ul className="network-log codex-cults">
              {(world?.religions ?? []).map((r) => (
                <li key={r.id}>
                  <b>{r.name}</b>
                  {r.kind ? ` · ${cultWord(r.kind)}` : ''}
                  {typeof r.adherents === 'number' ? ` · ${r.adherents} devotees` : ''}
                  {r.founder_lineage ? ` · first sung by ${r.founder_lineage}` : ''}
                </li>
              ))}
            </ul>
          )}
        </>
      ) : null}

      {tab === 'rules' ? (
        <ol className="network-log codex-rules">
          <li>
            <b>Found an organisation.</b> It binds to one community. You command its people and build
            its sites.
          </li>
          <li>
            <b>Your network grows from itself.</b> A new site must reach one of your own sites, or sit
            within 32 tiles of your town or people. Long-range sites are stepping stones.
          </li>
          <li>
            <b>Power and bandwidth limit service.</b> A site with no power serves nothing. Build power
            plants and substations, then data centres for capacity.
          </li>
          <li>
            <b>Higher tiers need a bigger network:</b> radio tower, data centre and dish at 3 sites;
            GPS and uplink at 6; orbital relay at 9; deep-space relay and undersea cable at 12.
          </li>
          <li>
            <b>Contracts pay.</b> Each completed contract pays credits and score, then the next one
            scales up. Infrastructure and site upgrades make every site stronger.
          </li>
          <li>
            <b>Bonds matter.</b> Allies, trade partners and merged networks share coverage and power;
            rivals, war and embargo allow attacks.
          </li>
          <li>
            <b>The sea is a road.</b> Undersea cable landings may stand on water and reach 220 tiles, so
            they connect continents.
          </li>
          <li>
            <b>Rooms are authoritative.</b> The server stamps your identity from your token; the host
            keeps the god tools.
          </li>
        </ol>
      ) : null}
    </Modal>
  )
}
