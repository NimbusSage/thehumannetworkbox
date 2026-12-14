import { useEffect, useRef, useState } from 'react'
import type { WorldState } from '../../shared/types'
import { sendSandboxCommand } from '../../simulation/commandBus'
import { Modal } from '../modals/Modal'
import { KIND_BELIEF, KindEmblem } from '../brand/kind-emblem'
import { API_BASE } from '../../shared/config'
import {
  buildRoomLink,
  clearRoomSession,
  createRoom,
  joinRoom,
  parseJoinInput,
  readRoomSession,
  roomLinkFromLocation,
  setRoomFog,
  type RoomSession,
} from '../../simulation/room'
import type { PeerLink } from '../../simulation/useSimulation'
import { channelFromPeer, createPeer, type Channel, type Peer } from '../../simulation/webrtc'

/**
 * The network command panel: found your company, give it standing
 * orders, build network sites (data centres and hyperscale campuses
 * included), and — as host/admin only — switch god tools on and off.
 * Every order goes through the sim, which checks that you own the
 * company and its people before anything moves.
 *
 * Local play uses player "local". A room link
 * (`?room=CODE&host=host:port`) gives you your room player id
 * (`p1`, `p2`, ...). The server rewrites `player` from your room
 * token, so the panel only needs to show the company you own.
 */

const CIV_ORDERS: { slug: string; label: string }[] = [
  { slug: 'expand', label: 'Expand coverage' },
  { slug: 'defend', label: 'Defend sites' },
  { slug: 'trade', label: 'Sell capacity' },
  { slug: 'research', label: 'Research fast' },
  { slug: 'harden', label: 'Harden security' },
  { slug: 'explore', label: 'Scout' },
  { slug: 'rest', label: 'Hold / rest' },
]

interface Props {
  world: WorldState | null
  onClose: () => void
  onOpenCodex?: () => void
  /** A spot chosen on the map, if the player just picked one. */
  pickedSpot?: { x: number; y: number } | null
  onPickOnMap?: () => void
  /** Attach a direct peer link (host serves its world, guest plays it). */
  onStartPeer?: (link: PeerLink) => boolean
  onStopPeer?: () => void
}

export function NetworkCommandPanel({
  world,
  onClose,
  onOpenCodex,
  pickedSpot,
  onPickOnMap,
  onStartPeer,
  onStopPeer,
}: Props) {
  const [session] = useState<RoomSession | null>(() => readRoomSession())
  const PLAYER = session?.player ?? 'local'
  const isRoomMember = !!session && !session.host_role
  const [linkPassword, setLinkPassword] = useState('')
  const [fogOn, setFogOn] = useState(() => session?.fog ?? true)
  const [joinPassword, setJoinPassword] = useState('')
  const [joinCode, setJoinCode] = useState('')
  const [needJoinPassword, setNeedJoinPassword] = useState(false)
  const [copied, setCopied] = useState(false)
  const link = roomLinkFromLocation()
  const defaultHost = API_BASE.replace(/^https?:\/\//, '')
  const [hostInput, setHostInput] = useState(link?.host ?? defaultHost)
  const shareLink = session ? buildRoomLink(session.code, session.host) : null

  useEffect(() => {
    // A friend link with no saved session: join once. If the room has
    // a password, the server says so and we show the password box.
    if (session || !link) return
    let live = true
    void joinRoom(link.code, link.host).then((result) => {
      if (!live) return
      if ('session' in result) {
        // The token is saved; reload so the websocket reconnects with it.
        window.location.reload()
      } else {
        setNeedJoinPassword(result.needsPassword === true)
      }
    })
    return () => {
      live = false
    }
    // Run once per panel open.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  const makeLink = async () => {
    const result = await createRoom(hostInput.trim(), linkPassword.trim() || undefined, fogOn)
    if ('session' in result) {
      window.location.href = buildRoomLink(result.session.code, result.session.host)
    } else {
      setStatus(result.error)
    }
  }

  const toggleFog = async () => {
    if (!session) return
    const next = await setRoomFog(session.host, session.token, !fogOn)
    if (next === null) setStatus('Could not change fog. Host token needed?')
    else {
      setFogOn(next)
      setStatus(next ? 'Fog is on for everyone in the room.' : 'Fog is off: everyone sees the whole map.')
    }
  }

  const joinByForm = async () => {
    // The code box also takes a whole room link (or CODE@host:port).
    const pasted = parseJoinInput(joinCode)
    const code = pasted?.code ?? (joinCode.trim() || link?.code || '')
    const host = pasted?.host ?? (hostInput.trim() || link?.host || defaultHost)
    const result = await joinRoom(code, host, joinPassword.trim() || undefined)
    if ('session' in result) {
      window.location.href = buildRoomLink(result.session.code, result.session.host)
    } else {
      setNeedJoinPassword(result.needsPassword === true)
      setStatus(result.error)
    }
  }

  const copyLink = async () => {
    if (!shareLink) return
    try {
      await navigator.clipboard.writeText(shareLink)
      setCopied(true)
    } catch {
      setCopied(false)
    }
  }

  const leaveRoom = () => {
    clearRoomSession()
    window.location.href = window.location.href.split('?')[0] ?? '/'
  }

  const net = world?.network_companies
  const mine = net?.companies.find((c) => c.owner === PLAYER && !c.defeated)
  const defeatedMine = net?.companies.find((c) => c.owner === PLAYER && c.defeated)
  const [kind, setKind] = useState('isp')
  const [name, setName] = useState('')
  const [buildKind, setBuildKind] = useState('tower')
  const [buildX, setBuildX] = useState('')
  const [buildY, setBuildY] = useState('')
  useEffect(() => {
    if (pickedSpot) {
      setBuildX(String(Math.round(pickedSpot.x)))
      setBuildY(String(Math.round(pickedSpot.y)))
    }
  }, [pickedSpot])
  const [renameOpen, setRenameOpen] = useState(false)
  const [renameTo, setRenameTo] = useState('')
  const [chatText, setChatText] = useState('')
  const [status, setStatus] = useState<string | null>(null)
  // Direct link (WebRTC): no server, the host's running world is served.
  const peerRef = useRef<Peer | null>(null)
  const peerChannelRef = useRef<Channel | null>(null)
  const [peerOffer, setPeerOffer] = useState<string | null>(null)
  const [peerAnswerIn, setPeerAnswerIn] = useState('')
  const [peerOfferIn, setPeerOfferIn] = useState('')
  const [peerAnswerOut, setPeerAnswerOut] = useState<string | null>(null)
  const [peerLive, setPeerLive] = useState(false)

  const beginPeerHost = async () => {
    const peer = createPeer({ role: 'host', onMessage: () => {} })
    peerRef.current = peer
    peerChannelRef.current = channelFromPeer(peer)
    const offer = await peer.createOffer()
    setPeerOffer(offer)
    setPeerLive(false)
  }

  const finishPeerHost = async () => {
    const peer = peerRef.current
    const channel = peerChannelRef.current
    if (!peer || !channel) return
    try {
      await peer.acceptAnswer(peerAnswerIn.trim())
    } catch {
      setStatus('That is not an answer link.')
      return
    }
    await peer.opened()
    const ok = onStartPeer?.({ role: 'host', channel, guestPlayer: 'peer' }) ?? false
    setPeerLive(ok)
    setStatus(ok ? 'Guest connected.' : 'Start your own world first (desktop or local play).')
  }

  const beginPeerGuest = async () => {
    const peer = createPeer({ role: 'guest', onMessage: () => {} })
    peerRef.current = peer
    const channel = channelFromPeer(peer)
    peerChannelRef.current = channel
    try {
      const answer = await peer.acceptOffer(peerOfferIn.trim())
      setPeerAnswerOut(answer)
      // The channel opens once the host takes the answer; then play its world.
      await peer.opened()
      setPeerLive(onStartPeer?.({ role: 'guest', channel }) ?? false)
    } catch {
      setStatus('That is not an offer link.')
    }
  }

  const endPeer = () => {
    onStopPeer?.()
    peerRef.current?.close()
    peerRef.current = null
    peerChannelRef.current = null
    setPeerOffer(null)
    setPeerAnswerOut(null)
    setPeerLive(false)
  }

  const center = () => {
    const grid = world?.grid
    return {
      x: Math.floor((grid?.width ?? 400) / 2),
      y: Math.floor((grid?.height ?? 200) / 2),
    }
  }

  const found = async () => {
    const c = center()
    const ok = await sendSandboxCommand({
      cmd: 'found_company',
      x: c.x,
      y: c.y,
      kind,
      name: name.trim() || 'My Network',
      player: PLAYER,
    })
    setStatus(ok ? 'Company founded. It is yours now.' : 'Could not found: kind taken, or no room.')
  }

  const refound = async () => {
    const c = center()
    const ok = await sendSandboxCommand({ cmd: 'refound_company', player: PLAYER, x: c.x, y: c.y })
    setStatus(ok ? 'New company founded.' : 'Could not refound here.')
  }

  const ships = net?.buildings ?? []
  const [aiKind, setAiKind] = useState('vendor')
  const [aiName, setAiName] = useState('')
  const [aiOffset, setAiOffset] = useState(0)

  const addAi = async () => {
    const grid = world?.grid
    const w = grid?.width ?? 400
    const h = grid?.height ?? 200
    const spots = [
      { x: Math.floor(w * 0.3), y: Math.floor(h * 0.3) },
      { x: Math.floor(w * 0.7), y: Math.floor(h * 0.35) },
      { x: Math.floor(w * 0.35), y: Math.floor(h * 0.7) },
      { x: Math.floor(w * 0.75), y: Math.floor(h * 0.7) },
    ]
    const spot = spots[aiOffset % spots.length]
    const ok = await sendSandboxCommand({
      cmd: 'add_ai_company',
      x: spot.x,
      y: spot.y,
      kind: aiKind,
      name: aiName.trim() || 'AI Net',
    })
    if (ok) setAiOffset((n) => n + 1)
    setStatus(
      ok
        ? 'AI company added. It builds and makes proposals on its own.'
        : 'Could not add AI: kind taken, or no room.',
    )
  }
  const build = async () => {
    if (!mine) return
    const chosen = ships.find((b) => b.slug === buildKind)
    if (chosen && (mine.sites ?? 0) < (chosen.unlock_sites ?? 0)) {
      setStatus(`Locked: ${chosen.label} needs ${chosen.unlock_sites} running sites first.`)
      return
    }
    const fallback = homeTown
      ? { x: homeTown.center[0], y: homeTown.center[1] }
      : center()
    const px = Number.parseInt(buildX, 10)
    const py = Number.parseInt(buildY, 10)
    const c = {
      x: Number.isFinite(px) ? px : fallback.x,
      y: Number.isFinite(py) ? py : fallback.y,
    }
    // Search a small ring for a free spot.
    for (let r = 0; r < 24; r += 4) {
      const ok = await sendSandboxCommand({
        cmd: 'build_for_company',
        company: mine.id,
        player: PLAYER,
        kind: buildKind,
        x: c.x + r,
        y: c.y + r,
      })
      if (ok) {
        setStatus(`Built near ${c.x + r}, ${c.y + r}.`)
        return
      }
    }
    setStatus('No free spot there. Try another x/y (undersea cables need water).')
  }

  const rename = async () => {
    if (!mine || !renameTo.trim()) return
    const ok = await sendSandboxCommand({
      cmd: 'rename_company',
      company: mine.id,
      player: PLAYER,
      name: renameTo.trim(),
    })
    setStatus(ok ? 'Renamed.' : 'Could not rename.')
    if (ok) setRenameOpen(false)
  }

  const upgradeInfra = async () => {
    if (!mine) return
    const ok = await sendSandboxCommand({ cmd: 'upgrade_infra', company: mine.id, player: PLAYER })
    setStatus(ok ? 'Infrastructure upgraded: every site reaches a little further.' : 'Could not upgrade: the next level needs more credits.')
  }

  const order = async (kind: 'move' | 'scout' | 'guard' | 'stop') => {
    if (!mine) return
    const fallback = homeTown ? { x: homeTown.center[0], y: homeTown.center[1] } : center()
    const px = Number.parseInt(buildX, 10)
    const py = Number.parseInt(buildY, 10)
    const at = {
      x: Number.isFinite(px) ? px : fallback.x,
      y: Number.isFinite(py) ? py : fallback.y,
    }
    const ok = await sendSandboxCommand({
      cmd: 'direct_order',
      company: mine.id,
      player: PLAYER,
      kind,
      x: at.x,
      y: at.y,
      radius: 24,
    })
    setStatus(
      ok
        ? `Order sent: ${kind} near ${at.x}, ${at.y}.`
        : 'No one of yours was in range for that order.',
    )
  }

  const upgradeSite = async (buildingId: number) => {
    if (!mine) return
    const ok = await sendSandboxCommand({
      cmd: 'upgrade_site',
      company: mine.id,
      player: PLAYER,
      building_id: buildingId,
    })
    setStatus(ok ? 'Site upgraded: more bandwidth and reach at that site.' : 'Could not upgrade that site: it needs credits, or is maxed.')
  }

  const say = async () => {
    const text = chatText.trim()
    if (!text) return
    const ok = await sendSandboxCommand({ cmd: 'chat', player: PLAYER, text })
    if (ok) setChatText('')
  }

  const others = (net?.companies ?? []).filter((c) => mine && c.id !== mine.id)
  const homeTown = mine ? world?.towns?.find((t) => t.lineage_id === mine.lineage) : undefined
  const networkKinds = new Set((net?.buildings ?? []).map((b) => b.slug))
  const mySites = mine
    ? (world?.network_sites ?? []).filter(
        (s) => s.company_id === mine.id && s.damage < 1 && networkKinds.has(s.kind),
      )
    : []
  const chatEnd = useRef<HTMLUListElement | null>(null)
  const chatCount = net?.chat?.length ?? 0
  useEffect(() => {
    const el = chatEnd.current
    if (el) el.scrollTop = el.scrollHeight
  }, [chatCount])
  const contractPct = Math.min(
    100,
    Math.round(
      ((mine?.contract_progress ?? 0) / Math.max(1, mine?.contract_target ?? 1)) * 100,
    ),
  )
  const relFor = (otherId: string) =>
    (net?.relations ?? []).find(
      (r) => (r.a === mine?.id && r.b === otherId) || (r.b === mine?.id && r.a === otherId),
    )
  const relationKinds = net?.relation_kinds ?? [
    { slug: 'ally', label: 'Ally (both agree)', needs_agreement: true, allows_hostility: false },
    {
      slug: 'trade_pact',
      label: 'Trade partner (both agree)',
      needs_agreement: true,
      allows_hostility: false,
    },
    {
      slug: 'merge',
      label: 'Merged network (both agree, highest trust)',
      needs_agreement: true,
      allows_hostility: false,
    },
    { slug: 'truce', label: 'Truce', needs_agreement: true, allows_hostility: false },
    { slug: 'rival', label: 'Rival', needs_agreement: false, allows_hostility: true },
    { slug: 'war', label: 'At war', needs_agreement: false, allows_hostility: true },
    { slug: 'embargo', label: 'Embargo', needs_agreement: false, allows_hostility: true },
    { slug: 'neutral', label: 'Neutral', needs_agreement: false, allows_hostility: false },
  ]

  const setRelation = async (other: string, relation: string) => {
    if (!mine) return
    const ok = await sendSandboxCommand({
      cmd: 'set_relation',
      company: mine.id,
      player: PLAYER,
      other,
      relation,
    })
    setStatus(
      ok
        ? relation === 'ally' || relation === 'trade_pact' || relation === 'truce'
          ? 'Proposal sent (or accepted). The other side must agree too.'
          : 'Relation set.'
        : 'Could not set that relation.',
    )
  }

  const declineRelation = async (other: string) => {
    if (!mine) return
    const ok = await sendSandboxCommand({
      cmd: 'decline_relation',
      company: mine.id,
      player: PLAYER,
      other,
    })
    setStatus(ok ? 'Proposal declined.' : 'Nothing to decline.')
  }

  const support = async (other: string, kind: 'fund' | 'teach') => {    if (!mine) return
    const ok = await sendSandboxCommand({
      cmd: 'support_company',
      company: mine.id,
      player: PLAYER,
      target_company: other,
      kind,
    })
    setStatus(
      ok
        ? kind === 'fund'
          ? 'Funds sent to your partner.'
          : 'Your partner’s people were taught the next secret.'
        : 'Could not help them: a rival, war or embargo blocks it, or they cannot take it yet.',
    )
  }

  const hostile = async (
    other: string,
    kind:
      'sabotage' | 'botnet' | 'power_cut' | 'raid' | 'expose' | 'patch' | 'audit' | 'darknet' | 'sell_kit',
  ) => {
    if (!mine) return
    const c = center()
    const ok = await sendSandboxCommand({
      cmd: 'hostile_act',
      company: mine.id,
      player: PLAYER,
      kind,
      target_company: other,
      x: c.x,
      y: c.y,
    })
    setStatus(
      ok
        ? 'Done. Watch trust and score move.'
        : 'Refused. Damage needs war, rivalry or embargo. Faction acts need the right company kind, no cooldown, and a damaged site (patch) or sites (audit).',
    )
  }

  return (
    <Modal open onClose={onClose} title="Network command" className="network-modal">
      {status ? <p className="network-status">{status}</p> : null}
      {onOpenCodex ? (
        <div className="network-row">
          <button type="button" onClick={onOpenCodex}>
            Field guide
          </button>
        </div>
      ) : null}

      <hr className="network-hr" />
      <h4>Play with friends (room link)</h4>
      {session ? (
        <>
          <p>
            You are player <b>{session.player}</b> in room <b>{session.code}</b>
            {session.host_role ? ' (host)' : ''} on {session.host}.
          </p>
          {shareLink ? (
            <div className="network-row">
              <input value={shareLink} readOnly size={44} onFocus={(e) => e.currentTarget.select()} />
              <button type="button" onClick={copyLink}>
                {copied ? 'Copied' : 'Copy link'}
              </button>
            </div>
          ) : null}
          {shareLink && !/^https?:/.test(shareLink) ? (
            <p className="network-note">
              This is the room query only (you are in the desktop app). Friends append it to the web app
              address they use.
            </p>
          ) : null}
          <p className="network-note">
            Send the link to a friend. They open it, join, and run their own company in the same world. The
            host keeps the god tools and can add AI companies.
          </p>
          {session.host_role ? (
            <div className="network-row">
              <button type="button" onClick={toggleFog}>
                Fog of war: {fogOn ? 'on' : 'off'}
              </button>
              <span className="network-note">
                {fogOn
                  ? 'Everyone, you included, sees only what their network reaches. Allies and merged partners share one map.'
                  : 'Everyone sees the whole map.'}
              </span>
            </div>
          ) : (
            <p className="network-note">
              Fog of war is {fogOn ? 'on' : 'off'} in this room (the host decides).
            </p>
          )}
          <button type="button" onClick={leaveRoom}>
            Leave room (back to local play)
          </button>
        </>
      ) : link || needJoinPassword ? (
        <>
          <p>
            Join room <b>{link?.code ?? joinCode.trim().toUpperCase()}</b> on {link?.host ?? hostInput}.
          </p>
          <div className="network-row">
            <input
              value={joinPassword}
              onChange={(e) => setJoinPassword(e.target.value)}
              placeholder="Room password (if any)"
              type="password"
              maxLength={64}
            />
            <button type="button" onClick={joinByForm}>
              Join room
            </button>
          </div>
          <p className="network-note">Wrong or missing password? Type it here and press Join room again.</p>
        </>
      ) : (
        <>
          <p className="network-note">
            Make a room on a host that runs with rooms on, then send the link to a friend. Host command:{' '}
            <code>THB_ROOMS=1 THB_SANDBOX=1 BIND_HOST=0.0.0.0</code>. A friend can only reach you at an
            address they can see (your LAN or overlay address), never loopback. Keep the bind on loopback
            unless you trust the network.
          </p>
          <div className="network-row">
            <input
              value={hostInput}
              onChange={(e) => setHostInput(e.target.value)}
              placeholder="host:port"
              size={22}
            />
            <input
              value={linkPassword}
              onChange={(e) => setLinkPassword(e.target.value)}
              placeholder="Password (needed unless the host allows open rooms)"
              type="password"
              maxLength={64}
            />
            <button type="button" onClick={makeLink}>
              Make room link
            </button>
          </div>
          <label className="network-note">
            <input type="checkbox" checked={fogOn} onChange={(e) => setFogOn(e.target.checked)} /> Fog of war
            (each player sees only what their network reaches; allies share a map)
          </label>
          <div className="network-row">
            <input
              value={joinCode}
              onChange={(e) => setJoinCode(e.target.value)}
              placeholder="Room code or link"
              maxLength={200}
            />
            <button type="button" onClick={joinByForm}>
              Join with code
            </button>
          </div>
        </>
      )}

      <hr className="network-hr" />
      <h4>Direct link (WebRTC, no server)</h4>
      <p className="network-note">
        A peer-to-peer link with no server and no relay: the host serves its own running world, and the
        two players exchange one short link each. They must be able to reach each other (same network or
        an overlay). Works from the desktop app or local play.
      </p>
      {peerLive ? (
        <button type="button" onClick={endPeer}>
          End direct link
        </button>
      ) : (
        <>
          <div className="network-row">
            <button type="button" onClick={beginPeerHost}>
              Host this world
            </button>
            {peerOffer ? (
              <input
                value={peerOffer}
                readOnly
                size={40}
                onFocus={(e) => e.currentTarget.select()}
                aria-label="Offer link to send"
              />
            ) : null}
          </div>
          {peerOffer ? (
            <div className="network-row">
              <input
                value={peerAnswerIn}
                onChange={(e) => setPeerAnswerIn(e.target.value)}
                placeholder="Paste your friend's answer link"
                size={40}
              />
              <button type="button" onClick={finishPeerHost}>
                Connect guest
              </button>
            </div>
          ) : null}
          <div className="network-row">
            <input
              value={peerOfferIn}
              onChange={(e) => setPeerOfferIn(e.target.value)}
              placeholder="Paste the host's offer link"
              size={40}
            />
            <button type="button" onClick={beginPeerGuest}>
              Join direct
            </button>
          </div>
          {peerAnswerOut ? (
            <>
              <p className="network-note">Send this answer back to the host:</p>
              <input
                value={peerAnswerOut}
                readOnly
                size={44}
                onFocus={(e) => e.currentTarget.select()}
                aria-label="Answer link to send back"
              />
            </>
          ) : null}
        </>
      )}

      {!net ? (
        <p>No world yet. Wait for the map, then open this panel again.</p>
      ) : mine ? (
        <>
          <p>
            <KindEmblem kind={mine.kind} /> <b>{mine.name}</b> — {mine.kind_label}{' '}
            <button
              type="button"
              onClick={() => {
                setRenameOpen((open) => !open)
                setRenameTo(mine.name)
              }}
            >
              Rename
            </button>
            <br />
            Treasury {mine.treasury} · Users {mine.connected_users ?? mine.users} · Trust{' '}
            {Math.round(mine.trust)} · Score {mine.score}
            <br />
            Power {mine.power_supply ?? 0} supply / {mine.power_demand ?? 0} used · Bandwidth{' '}
            {mine.bandwidth ?? 0} ({mine.bandwidth_used ?? 0} used)
            <br />
            Towns {mine.towns_connected ?? 0} · Sites {mine.sites ?? 0}
            {mine.has_datacenter ? ' · data centre ✓' : ''}
            {mine.has_ai_core ? ' · hyperscale campus ✓' : ''}
            {mine.has_gps ? ' · GPS ✓' : ''}
            {mine.has_satellite_uplink ? ' · satellite uplink ✓' : ''}
            {mine.has_orbital_relay ? ' · orbital relay ✓' : ''}
            {mine.has_deep_space_relay ? ' · deep-space relay ✓' : ''}
            {(mine.gps_precision ?? 0) > 0 ? ` · GPS precision ${mine.gps_precision}` : ''}
            {(mine.orbit_latency_ms ?? 0) > 40 ? ` · space latency ${mine.orbit_latency_ms} ms` : ''}
            {(mine.orbit_latency_ms ?? 0) >= 180 ? ' (slow link: town income cut by 1/4)' : ''}
            {mine.order ? ` · order: ${mine.order}` : ''}
            <br />
            Incidents {mine.incidents ?? 0}
            {mine.last_incident_kind ? ` (last: ${mine.last_incident_kind})` : ''} · Kept promises{' '}
            {mine.kept_promises ?? 0} · Betrayals {mine.betrayals ?? 0}
            {mine.patches_done ? ` · Patches done ${mine.patches_done}` : ''}
            {mine.darknet_income ? ` · Darknet income ${mine.darknet_income}` : ''}
            {mine.kit_sold ? ` · Kits sold ${mine.kit_sold}` : ''}
            {mine.audits_done ? ` · Audits done ${mine.audits_done}` : ''}
            {mine.spectrum_fees ? ` · Spectrum fees ${mine.spectrum_fees}` : ''}
            {mine.contract_label ? (
              <>
                <br />
                Contract: {mine.contract_label} ({mine.contract_progress ?? 0}/
                {mine.contract_target ?? 0}) → {mine.contract_reward ?? 0} credits · done {mine.contracts_done ?? 0}
              </>
            ) : null}
            {mine.strength ? (
              <>
                <br />
                Strength: {mine.strength}
                <br />
                Weakness: {mine.weakness}
              </>
            ) : null}
          </p>
          {renameOpen ? (
            <div className="network-row">
              <input
                value={renameTo}
                onChange={(e) => setRenameTo(e.target.value)}
                maxLength={40}
                placeholder="New company name"
              />
              <button type="button" onClick={rename}>
                Save name
              </button>
            </div>
          ) : null}
          <div className="network-row">
            <span>Infrastructure level {mine.infra_level ?? 0}/5</span>
            {mine.infra_next_cost != null ? (
              <button type="button" onClick={upgradeInfra}>
                Upgrade ({mine.infra_next_cost} credits)
              </button>
            ) : (
              <span>maxed</span>
            )}
          </div>
          {mine.contract_label ? (
            <div
              className="network-progress"
              title={`${mine.contract_label}: ${mine.contract_progress ?? 0} of ${mine.contract_target ?? 0}`}
            >
              <i style={{ width: `${contractPct}%` }} />
            </div>
          ) : null}
          {(mine.power_demand ?? 0) > (mine.power_supply ?? 0) ? (
            <p className="network-note">
              Power short: {mine.power_supply ?? 0} supply for {mine.power_demand ?? 0} demand. Sites only
              serve towns up to what your power and bandwidth can carry. Build a power plant or substation.
            </p>
          ) : null}
          {(mine.bandwidth_used ?? 0) > (mine.bandwidth ?? 0) ? (
            <p className="network-note">Bandwidth full: towns beyond your capacity are not served.</p>
          ) : null}
          <div className="network-row">
            {CIV_ORDERS.map((o) => (
              <button
                key={o.slug}
                type="button"
                onClick={async () => {
                  const ok = await sendSandboxCommand({
                    cmd: 'civ_order',
                    company: mine.id,
                    player: PLAYER,
                    order: o.slug,
                  })
                  setStatus(ok ? `Order: ${o.label}.` : 'Order refused.')
                }}
              >
                {o.label}
              </button>
            ))}
            <span>People near x/y:</span>
            {(
              [
                ['move', 'Move here'],
                ['scout', 'Scout here'],
                ['guard', 'Guard here'],
                ['stop', 'Hold'],
              ] as const
            ).map(([kind, label]) => (
              <button key={kind} type="button" onClick={() => order(kind)}>
                {label}
              </button>
            ))}
          </div>
          <div className="network-row">
            <select value={buildKind} onChange={(e) => setBuildKind(e.target.value)}>
              {ships.map((b) => (
                <option
                  key={b.slug}
                  value={b.slug}
                  disabled={(mine.sites ?? 0) < (b.unlock_sites ?? 0)}
                >
                  {b.label}
                  {b.cost != null ? ` — ${b.cost}` : ''}
                  {b.power_use != null ? `, power ${b.power_use}` : ''}
                  {b.bandwidth != null ? `, bw ${b.bandwidth}` : ''}
                  {b.range != null ? `, range ${b.range}` : ''}
                  {b.unlock_sites ? ` · needs ${b.unlock_sites} sites` : ''}
                </option>
              ))}
            </select>
            <input
              value={buildX}
              onChange={(e) => setBuildX(e.target.value)}
              placeholder={homeTown ? String(homeTown.center[0]) : 'x'}
              inputMode="numeric"
              size={4}
            />
            <input
              value={buildY}
              onChange={(e) => setBuildY(e.target.value)}
              placeholder={homeTown ? String(homeTown.center[1]) : 'y'}
              inputMode="numeric"
              size={4}
            />
            <button type="button" onClick={build}>
              Build
            </button>
            {onPickOnMap ? (
              <button type="button" onClick={onPickOnMap}>
                Pick on map
              </button>
            ) : null}
          </div>
          <p className="network-note">
            Your network grows from itself: a new site must reach from one of your own sites, or sit near your
            town or people. Long-range sites (a radio tower, an undersea cable) are the stepping stones that let
            you leap further. Empty x/y builds at your home town.
          </p>
          {mySites.length > 0 ? (
            <>
              <h4>Sites you run</h4>
              <ul className="network-log network-sites">
                {mySites.slice(0, 12).map((s) => (
                  <li key={s.building_id}>
                    {s.kind} at {s.x},{s.y} · level {s.level}/3{' '}
                    {s.level < 3 ? (
                      <button type="button" onClick={() => upgradeSite(s.building_id)}>
                        Upgrade ({s.next_cost})
                      </button>
                    ) : (
                      <span>maxed</span>
                    )}
                  </li>
                ))}
              </ul>
            </>
          ) : null}
          <p className="network-note">
            Data centres and hyperscale campuses are a build path for every company: regional data centre
            first, then the hyperscale campus. GPS and space relays are also a path for every company: GPS
            first for precision, then satellite uplink, orbital relay, and deep-space relay for huge range at
            growing delay.
          </p>
          <p className="network-note">
            Orders now bite: Expand coverage reaches 1/4 farther. Scout adds 1/10 bandwidth. Defend cuts
            attacks. Research cuts faults and adds score. Sell capacity pays more. Hold/rest pays half.
          </p>
          {net.satellites && net.satellites.length > 0 ? (
            <>
              <h4>Sky fleet</h4>
              <ul className="network-log">
                {net.satellites.map((s, i) => (
                  <li key={`${s.company_id}-${s.kind}-${i}`}>
                    {s.label} — {s.company_name}: angle {s.angle_deg}°, height {s.altitude_km} km, reach{' '}
                    {s.coverage} tiles
                  </li>
                ))}
              </ul>
              <p className="network-note">
                Each satellite stands in for one working ground space site. The angle moves as time passes. A
                slow link (180 ms or more, like deep space) cuts town income by 1/4.
              </p>
            </>
          ) : null}
          <hr className="network-hr" />
          {!isRoomMember && (
            <>
              <h4>Add an AI rival company</h4>
              <div className="network-row">
                <select value={aiKind} onChange={(e) => setAiKind(e.target.value)}>
                  {(net.kinds ?? []).map((k) => (
                    <option key={k.slug} value={k.slug} disabled={k.taken}>
                      {k.label}
                      {k.taken ? ' (taken)' : ''}
                    </option>
                  ))}
                </select>
                <input
                  value={aiName}
                  onChange={(e) => setAiName(e.target.value)}
                  placeholder="AI name"
                  maxLength={40}
                />
                <button type="button" onClick={addAi}>
                  Add AI company
                </button>
              </div>
              <p className="network-note">
                AI companies keep a standing order, build near their home town, accept and propose bonds, and
                raid under war or rivalry.
              </p>
            </>
          )}
          {net.leaderboard && net.leaderboard.length > 0 ? (
            <>
              <hr className="network-hr" />
              <h4>Leaderboard</h4>
              <ol className="network-log">
                {net.leaderboard.slice(0, 8).map((r) => (
                  <li key={r.id}>
                    #{r.rank} <KindEmblem kind={r.kind} /> {r.name} — score {r.score}, users {r.connected_users},
                    bandwidth {r.bandwidth}, trust {r.trust}
                    {r.defeated ? ' (defeated)' : ''}
                  </li>
                ))}
              </ol>
            </>
          ) : null}
          {net.incidents && net.incidents.length > 0 ? (
            <>
              <hr className="network-hr" />
              <h4>Recent incidents</h4>
              <ul className="network-log">
                {net.incidents.slice(0, 8).map((e, i) => (
                  <li key={i}>
                    tick {e.tick}: {e.company_name} — {e.kind}: {e.detail}
                  </li>
                ))}
              </ul>
            </>
          ) : null}
          <hr className="network-hr" />
          <h4>Relations, truces and war</h4>
          {others.length === 0 ? (
            <p className="network-note">
              No other companies yet. Found or invite another company, then set your relation here.
            </p>
          ) : (
            others.map((o) => {
              const rel = relFor(o.id)
              const hostileOk =
                rel?.relation === 'rival' || rel?.relation === 'war' || rel?.relation === 'embargo'
              return (
                <div key={o.id} className="network-rel">
                  <p>
                    <KindEmblem kind={o.kind} /> <b>{o.name}</b> ({o.kind_label}) —{' '}
                    {rel ? (
                      <>
                        {rel.relation_label}, trust {Math.round(rel.trust)}
                        {rel.until_tick ? `, until tick ${rel.until_tick}` : ''}
                      </>
                    ) : (
                      'Neutral'
                    )}
                    {rel?.proposed ? (
                      <>
                        {' '}
                        · waiting: {rel.proposed_by === mine.id
                          ? 'they must agree to'
                          : 'you must answer'}{' '}
                        {rel.proposed}
                      </>
                    ) : null}
                    {o.defeated ? ' · defeated' : ''}
                  </p>
                  <div className="network-row">
                    {relationKinds.map((k) => (
                      <button key={k.slug} type="button" onClick={() => setRelation(o.id, k.slug)}>
                        {k.label}
                        {k.needs_agreement ? ' ○' : ''}
                      </button>
                    ))}
                    {rel?.proposed && rel.proposed_by !== mine.id ? (
                      <button type="button" onClick={() => declineRelation(o.id)}>
                        Decline proposal
                      </button>
                    ) : null}
                  </div>
                  <div className="network-row">
                    <button type="button" onClick={() => support(o.id, 'fund')}>
                      Fund 50 (collaborate)
                    </button>
                    <button type="button" onClick={() => support(o.id, 'teach')}>
                      Teach tech (collaborate)
                    </button>
                  </div>
                  <div className="network-row">
                    <button type="button" onClick={() => hostile(o.id, 'sabotage')} disabled={!hostileOk}>
                      Sabotage nearest site
                    </button>
                    <button type="button" onClick={() => hostile(o.id, 'botnet')} disabled={!hostileOk}>
                      Botnet / DDoS
                    </button>
                    <button type="button" onClick={() => hostile(o.id, 'power_cut')} disabled={!hostileOk}>
                      Cut power
                    </button>
                    <button type="button" onClick={() => hostile(o.id, 'raid')} disabled={!hostileOk}>
                      Raid
                    </button>
                    {mine.kind === 'white_hat' ? (
                      <>
                        <button type="button" onClick={() => hostile(o.id, 'expose')}>
                          Expose (White Hat)
                        </button>
                        <button type="button" onClick={() => hostile(o.id, 'patch')}>
                          Patch most damaged site (White Hat)
                        </button>
                      </>
                    ) : null}
                    {mine.kind === 'regulator' ? (
                      <button type="button" onClick={() => hostile(o.id, 'audit')}>
                        Audit fee 25 (Regulator)
                      </button>
                    ) : null}
                    {mine.kind === 'black_hat' ? (
                      <button type="button" onClick={() => hostile(o.id, 'darknet')}>
                        Darknet income (Black Hat)
                      </button>
                    ) : null}
                    {mine.kind === 'vendor' ? (
                      <button type="button" onClick={() => hostile(o.id, 'sell_kit')}>
                        Sell kit 20 (Vendor)
                      </button>
                    ) : null}
                  </div>
                  {!hostileOk ? (
                    <p className="network-note">
                      Attacks need Rival, War or Embargo first. Allies, partners and truces are safe; a merged network is one side and cannot attack itself.
                    </p>
                  ) : null}
                </div>
              )
            })
          )}
        </>
      ) : defeatedMine ? (
        <>
          <p>
            <b>{defeatedMine.name}</b> has no people left. You can refound a new company of the same kind.
          </p>
          <button type="button" onClick={refound}>
            Refound (new start)
          </button>
        </>
      ) : (
        <>
          <p>Pick an organisation and found it near your people. Your network grows from there, one reach at a time.</p>
          {!isRoomMember && (
            <div className="network-row">
              <select value={aiKind} onChange={(e) => setAiKind(e.target.value)}>
                {(net.kinds ?? []).map((k) => (
                  <option key={k.slug} value={k.slug} disabled={k.taken}>
                    {k.label}
                    {k.taken ? ' (taken)' : ''}
                  </option>
                ))}
              </select>
              <input
                value={aiName}
                onChange={(e) => setAiName(e.target.value)}
                placeholder="AI name"
                maxLength={40}
              />
              <button type="button" onClick={addAi}>
                Add AI company
              </button>
            </div>
          )}
          <div className="network-kinds">
            {(net.kinds ?? []).map((k) => (
              <label key={k.slug} className={k.taken ? 'taken' : ''}>
                <input
                  type="radio"
                  name="network-kind"
                  value={k.slug}
                  checked={kind === k.slug}
                  disabled={k.taken}
                  onChange={() => setKind(k.slug)}
                />
                <span>
                  <KindEmblem kind={k.slug} /> <b>{k.label}</b>
                  {k.taken ? ' (taken)' : ''}
                  <br />
                  {k.blurb}
                  {KIND_BELIEF[k.slug] ? (
                    <>
                      <br />
                      <i>“{KIND_BELIEF[k.slug]}”</i>
                    </>
                  ) : null}
                </span>
              </label>
            ))}
          </div>
          <div className="network-row">
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Company name"
              maxLength={40}
            />
            <button type="button" onClick={found}>
              Found company
            </button>
          </div>
        </>
      )}

      {net ? (
        <>
          <hr className="network-hr" />
          <h4>Room chat</h4>
          <ul className="network-log network-chat" ref={chatEnd}>
            {(net.chat ?? []).slice(-12).map((m, i) => (
              <li key={`${m.tick}-${i}`}>
                <b>{m.name}</b> ({m.player}): {m.text}
              </li>
            ))}
            {(net.chat ?? []).length === 0 ? <li>No messages yet.</li> : null}
          </ul>
          <div className="network-row">
            <input
              value={chatText}
              onChange={(e) => setChatText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void say()
              }}
              placeholder="Say something to the room"
              maxLength={200}
            />
            <button type="button" onClick={say}>
              Send
            </button>
          </div>
          <hr className="network-hr" />
          <p>
            All companies:{' '}
            {net.companies.length === 0
              ? 'none yet'
              : net.companies.map((c, i) => (
                  <span key={c.id}>
                    {i > 0 ? ' · ' : ''}
                    <KindEmblem kind={c.kind} /> {c.name} ({c.kind_label}){c.defeated ? ' — defeated' : ''}
                  </span>
                ))}
          </p>
          <div className="network-row">
            {!isRoomMember &&
              (net.admin_enabled ? (
                <button
                  type="button"
                  onClick={async () => {
                    await sendSandboxCommand({ cmd: 'admin_off', actor: PLAYER })
                  }}
                >
                  Admin tools: ON — turn off
                </button>
              ) : (
                <button
                  type="button"
                  onClick={async () => {
                    await sendSandboxCommand({ cmd: 'admin_on', actor: PLAYER })
                  }}
                >
                  Admin tools: off — turn on (host only, logged)
                </button>
              ))}
          </div>
          {net.admin_log.length > 0 ? (
            <ul className="network-log">
              {net.admin_log.slice(0, 5).map((e, i) => (
                <li key={i}>
                  tick {e.tick}: {e.actor} {e.action} — {e.detail}
                </li>
              ))}
            </ul>
          ) : null}
        </>
      ) : null}
    </Modal>
  )
}
