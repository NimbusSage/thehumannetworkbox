import { describe, expect, it } from 'vitest'
import { guestPeerRoom, hostPeerRoom, type Channel, type SimPort } from './bridge'

/** Two ends of one in-memory channel. */
function channelPair(): [Channel, Channel] {
  let a: Channel
  let b: Channel
  a = { onMessage: null, onClose: null, send: (d) => (b.onMessage?.(d.slice()), true) }
  b = { onMessage: null, onClose: null, send: (d) => (a.onMessage?.(d.slice()), true) }
  return [a, b]
}

function fakeSim() {
  const posted: Array<Record<string, unknown>> = []
  const sim: SimPort = {
    postMessage: (m) => posted.push(m as Record<string, unknown>),
    onmessage: null,
  }
  return { sim, posted, deliver: (data: unknown) => sim.onmessage?.({ data }) }
}

function guest() {
  const frames: Array<string | Uint8Array> = []
  const outcomes: unknown[] = []
  return { frames, outcomes, sink: { onFrame: (f: string | Uint8Array) => frames.push(f), onOutcome: (o: unknown) => outcomes.push(o) } }
}

describe('the peer room relay', () => {
  it('mirrors the host simulation frames to the guest, text and binary', () => {
    const [hostCh, guestCh] = channelPair()
    const { sim, deliver } = fakeSim()
    hostPeerRoom(hostCh, sim)
    const { frames, sink } = guest()
    guestPeerRoom(guestCh, sink)
    deliver({ type: 'frame', frame: '{"tick":5}' })
    deliver({ type: 'frame', frame: new Uint8Array([1, 2, 3]) })
    expect(frames[0]).toBe('{"tick":5}')
    expect(frames[1]).toEqual(new Uint8Array([1, 2, 3]))
  })

  it('runs a guest command on the host and routes its outcome back', () => {
    const [hostCh, guestCh] = channelPair()
    const { sim, posted, deliver } = fakeSim()
    hostPeerRoom(hostCh, sim)
    const { outcomes, sink } = guest()
    const room = guestPeerRoom(guestCh, sink)
    const guestId = room.sendCommand('{"cmd":"found_company"}')
    expect(guestId).toBe(1)
    expect(posted).toHaveLength(1)
    expect(posted[0]).toMatchObject({ type: 'command' })
    expect(JSON.parse(posted[0]!.json as string)).toEqual({ cmd: 'found_company', player: 'peer' })
    const hostId = posted[0]!.requestId as number
    expect(hostId).toBeGreaterThanOrEqual(1_000_000_000)
    expect(posted[0]!.deadlineAt).toBeTypeOf('number')
    deliver({ type: 'command_result', requestId: hostId, ok: true, json: '{"done":1}' })
    expect(outcomes).toEqual([{ type: 'command_result', requestId: 1, ok: true, json: '{"done":1}' }])
    // A second guest command gets a fresh host id.
    room.sendCommand('{"cmd":"civ_order"}')
    expect(posted[1]!.requestId).not.toBe(hostId)
  })

  it('tells the guest who it is, and rewrites a forged player', () => {
    const [hostCh, guestCh] = channelPair()
    const { sim, posted } = fakeSim()
    const hellos: string[] = []
    const room = guestPeerRoom(guestCh, { onFrame() {}, onOutcome() {}, onHello: (p) => hellos.push(p) })
    hostPeerRoom(hostCh, sim, { guestPlayer: 'peer' })
    expect(hellos).toEqual(['peer'])
    room.sendCommand('{"cmd":"rename_company","player":"local","name":"X"}')
    expect(JSON.parse(posted[0]!.json as string)).toEqual({
      cmd: 'rename_company',
      player: 'peer',
      name: 'X',
    })
  })

  it('does not forward an outcome that no guest asked for', () => {
    const [hostCh, guestCh] = channelPair()
    const { sim, deliver } = fakeSim()
    hostPeerRoom(hostCh, sim)
    const { outcomes, sink } = guest()
    guestPeerRoom(guestCh, sink)
    deliver({ type: 'command_result', requestId: 7, ok: true })
    expect(outcomes).toEqual([])
  })

  it('keeps the host local UI receiving worker messages', () => {
    const [hostCh] = channelPair()
    const { sim, deliver } = fakeSim()
    const local: unknown[] = []
    sim.onmessage = (e) => local.push(e.data)
    hostPeerRoom(hostCh, sim)
    deliver({ type: 'frame', frame: 'x' })
    expect(local).toEqual([{ type: 'frame', frame: 'x' }])
  })

  it('restores the host handler when the channel closes', () => {
    const [hostCh] = channelPair()
    const { sim } = fakeSim()
    const previous = () => {}
    sim.onmessage = previous
    const relay = hostPeerRoom(hostCh, sim)
    expect(sim.onmessage).not.toBe(previous)
    relay.close()
    expect(sim.onmessage).toBe(previous)
  })
})
