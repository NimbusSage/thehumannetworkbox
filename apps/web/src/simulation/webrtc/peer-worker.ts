// A Worker-shaped facade over a guest peer channel, so the wasm simulation
// path in useSimulation can run against a world hosted by a friend's browser.
// The hook keeps talking to "the worker"; this forwards its commands to the
// host and replays the host's frames and outcomes back as worker messages.
//
// What a guest cannot do (save its own copy, reload the page, store the
// world) is answered locally and harmlessly. What it can do (send commands,
// ask for a full frame) goes over the channel.

import { guestPeerRoom, type Channel, type GuestRelay } from './bridge'

export interface WorkerLike {
  onmessage: ((event: { data: unknown }) => void) | null
  onerror: ((event: ErrorEvent) => void) | null
  postMessage(message: unknown): void
  terminate(): void
}

interface HookMessage {
  type?: string
  requestId?: number
  json?: string
  [key: string]: unknown
}

/**
 * Present a guest peer channel as the simulation worker the hook expects.
 * Request ids are translated both ways so each answer reaches the caller that
 * asked, and a full frame is requested up front (a guest has no base yet).
 */
export function peerWorker(channel: Channel): WorkerLike {
  const byGuestRequest = new Map<number, number>()
  let relay: GuestRelay
  const deliver = (data: unknown) => worker.onmessage?.({ data })

  const worker: WorkerLike = {
    onmessage: null,
    onerror: null,
    postMessage(message: unknown) {
      const m = message as HookMessage
      switch (m.type) {
        case 'command':
          if (typeof m.json === 'string' && typeof m.requestId === 'number') {
            const guest = relay.sendCommand(m.json)
            byGuestRequest.set(guest, m.requestId)
          }
          return
        case 'full_frame':
          relay.requestFullFrame()
          return
        case 'save':
          deliver({ type: 'save_result', requestId: m.requestId, ok: true })
          return
        case 'retry_storage':
          deliver({ type: 'storage_retry_result', requestId: m.requestId, ok: true })
          return
        case 'prepare_reload':
          // A guest has no local world to reload; refusing keeps the page (and the link) alive.
          deliver({ type: 'reload_result', requestId: m.requestId, ok: false })
          return
        case 'pause':
        case 'resume':
        case 'speed':
          // The host owns the clock.
          deliver({ type: 'runtime_result', requestId: m.requestId, ok: false })
          return
        case 'org_detail':
        case 'org_life':
          deliver({
            type: m.type === 'org_detail' ? 'org_detail_result' : 'org_life_result',
            requestId: m.requestId,
            json: null,
          })
          return
        case 'stop':
          relay.close()
          return
        default:
          // start, visibility, resume: the host decides these.
          return
      }
    },
    terminate() {
      relay.close()
    },
  }

  relay = guestPeerRoom(channel, {
    onFrame: (frame) => deliver({ type: 'frame', frame }),
    onOutcome: (outcome) => {
      const o = outcome as HookMessage
      const hookId = typeof o.requestId === 'number' ? byGuestRequest.get(o.requestId) : undefined
      if (hookId !== undefined && typeof o.requestId === 'number') {
        byGuestRequest.delete(o.requestId)
        deliver({ ...o, requestId: hookId })
      } else {
        deliver(o)
      }
    },
    onClosed: () => deliver({ type: 'error', message: 'the host closed the link', fatal: false }),
  })
  // Let the hook leave its loading state; a guest persists nothing itself.
  queueMicrotask(() => deliver({ type: 'ready', paused: false, tick: 0, restored: false }))
  // No base frame yet.
  relay.requestFullFrame()
  return worker
}
