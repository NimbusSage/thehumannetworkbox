import { describe, expect, it } from 'vitest'
import { hostPeerRoom, type Channel, type SimPort } from './bridge'
import { peerWorker } from './peer-worker'

function channelPair(): [Channel, Channel] {
  let a: Channel
  let b: Channel
  a = { onMessage: null, onClose: null, send: (d) => (b.onMessage?.(d.slice()), true) }
  b = { onMessage: null, onClose: null, send: (d) => (a.onMessage?.(d.slice()), true) }
  return [a, b]
}

function fakeSim() {
  const posted: Array<Record<string, unknown>> = []
  const sim: SimPort = { postMessage: (m) => posted.push(m as Record<string, unknown>), onmessage: null }
  return { sim, posted, deliver: (data: unknown) => sim.onmessage?.({ data }) }
}

async function setup() {
  const [hostCh, guestCh] = channelPair()
  const { sim, posted, deliver } = fakeSim()
  // The host is already serving when a guest arrives.
  hostPeerRoom(hostCh, sim)
  const worker = peerWorker(guestCh)
  const got: Array<Record<string, unknown>> = []
  worker.onmessage = (e) => got.push(e.data as Record<string, unknown>)
  await Promise.resolve()
  return { worker, got, posted, deliver }
}

describe('a guest peer as the simulation worker', () => {
  it('announces ready and asks for a full frame', async () => {
    const { got, posted } = await setup()
    expect(got.map((m) => m.type)).toContain('ready')
    expect(posted).toContainEqual({ type: 'full_frame' })
  })

  it('forwards a command and maps the outcome back to the hook request id', async () => {
    const { worker, got, posted, deliver } = await setup()
    posted.length = 0
    worker.postMessage({ type: 'command', json: '{"cmd":"found_company"}', requestId: 5 })
    const cmd = posted.find((m) => m.type === 'command')!
    expect(cmd).toBeTruthy()
    deliver({ type: 'command_result', requestId: cmd.requestId, ok: true, outcome: { applied: true } })
    expect(got).toContainEqual({
      type: 'command_result',
      requestId: 5,
      ok: true,
      outcome: { applied: true },
    })
  })

  it('answers the local requests a guest cannot really serve', async () => {
    const { worker, got } = await setup()
    worker.postMessage({ type: 'save', requestId: 1 })
    worker.postMessage({ type: 'prepare_reload', requestId: 2 })
    worker.postMessage({ type: 'pause', requestId: 3 })
    worker.postMessage({ type: 'org_detail', id: 'x', requestId: 4 })
    expect(got).toEqual(
      expect.arrayContaining([
        { type: 'save_result', requestId: 1, ok: true },
        { type: 'reload_result', requestId: 2, ok: false },
        { type: 'runtime_result', requestId: 3, ok: false },
        { type: 'org_detail_result', requestId: 4, json: null },
      ]),
    )
  })

  it('replays the host frames as worker frame messages', async () => {
    const { got, deliver } = await setup()
    deliver({ type: 'frame', frame: '{"tick":9}' })
    expect(got).toContainEqual({ type: 'frame', frame: '{"tick":9}' })
  })
})
