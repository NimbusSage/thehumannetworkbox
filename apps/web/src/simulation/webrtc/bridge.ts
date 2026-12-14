// The room message relay on top of a peer data channel. The host already
// runs the world in its local simulation (the wasm worker in the browser,
// the same engine the server runs); the bridge forwards its frames to the
// guest and the guest's commands back to it, with request ids translated so
// each side's answers reach the right caller.
//
// Wire format, one byte of kind then the payload:
//   0 frame   [0 = text | 1 = binary][frame]
//   1 command  JSON { id, json }
//   2 outcome  JSON, the worker's outcome with the guest's request id
//   3 hello    the guest's player id, so it can attribute itself
//   4 full     the guest asks for a full frame (it has no base yet)

import type { Peer } from './peer'

export const MsgKind = { Frame: 0, Command: 1, Outcome: 2, Hello: 3, FullFrame: 4 } as const

/** The host's local simulation, as the bridge sees it. A Worker fits. */
export interface SimPort {
  postMessage(message: unknown): void
  onmessage: ((event: { data: unknown }) => void) | null
}

/** One end of the data channel. A `Peer` is wrapped into this. */
export interface Channel {
  send(data: Uint8Array<ArrayBuffer>): boolean
  onMessage: ((data: Uint8Array) => void) | null
  onClose: (() => void) | null
}

/** What the guest does with what the host sends. */
export interface GuestSink {
  onFrame(frame: string | Uint8Array): void
  onOutcome(outcome: unknown): void
  onHello?(player: string): void
  onClosed?(): void
}

/** Guest request ids start far above a host's own (small, from 1). */
const HOST_REQUEST_BASE: number = 1_000_000_000
/** A guest command's deadline, measured on the host's clock. */
const COMMAND_DEADLINE_MS = 4_500

const text = new TextEncoder()
const decoder = new TextDecoder()

export function encodeMessage(kind: number, payload: Uint8Array): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(payload.length + 1)
  out[0] = kind
  out.set(payload, 1)
  return out
}

export function decodeMessage(data: Uint8Array): { kind: number; payload: Uint8Array } | null {
  if (data.length < 1) return null
  return { kind: data[0]!, payload: data.subarray(1) }
}

function encodeFrame(frame: string | Uint8Array): Uint8Array {
  const isText = typeof frame === 'string'
  const body = isText ? text.encode(frame) : frame
  const out = new Uint8Array(body.length + 1)
  out[0] = isText ? 0 : 1
  out.set(body, 1)
  return out
}

function decodeFrame(payload: Uint8Array): string | Uint8Array {
  const body = payload.subarray(1)
  return payload[0] === 0 ? decoder.decode(body) : body.slice()
}

export interface HostRelay {
  close(): void
}

export interface HostRelayOptions {
  /**
   * The player id the guest acts as. Its commands have `player` rewritten to
   * this, like the hosted room's token rewrite, so a guest cannot act as the
   * host. Defaults to `peer`.
   */
  guestPlayer?: string
}

/**
 * Host side: mirror the local simulation's frames to the guest and run the
 * guest's commands on it. The local UI keeps working: the previous
 * `onmessage` handler is still called.
 */
export function hostPeerRoom(
  channel: Channel,
  sim: SimPort,
  options: HostRelayOptions = {},
): HostRelay {
  const guestPlayer = options.guestPlayer ?? 'peer'
  const previous = sim.onmessage
  const route = new Map<number, number>()
  let nextHostRequest = HOST_REQUEST_BASE
  // Tell the guest who it is before any frame.
  channel.send(encodeMessage(MsgKind.Hello, text.encode(guestPlayer)))
  sim.onmessage = (event) => {
    previous?.(event)
    const m = event.data as { type?: string; frame?: string | Uint8Array; requestId?: number }
    if (m?.type === 'frame' && m.frame !== undefined) {
      channel.send(encodeMessage(MsgKind.Frame, encodeFrame(m.frame)))
    } else if (typeof m?.requestId === 'number') {
      // Any result the worker sends for a guest command (command_result,
      // runtime_result, ...) goes back to the guest that asked.
      const guestId = route.get(m.requestId)
      if (guestId === undefined) return
      route.delete(m.requestId)
      const payload = text.encode(JSON.stringify({ ...m, requestId: guestId }))
      channel.send(encodeMessage(MsgKind.Outcome, payload))
    }
  }
  channel.onMessage = (data) => {
    const d = decodeMessage(data)
    if (!d) return
    if (d.kind === MsgKind.FullFrame) {
      sim.postMessage({ type: 'full_frame' })
      return
    }
    if (d.kind !== MsgKind.Command) return
    let msg: { id?: unknown; json?: unknown }
    try {
      msg = JSON.parse(decoder.decode(d.payload)) as { id?: unknown; json?: unknown }
    } catch {
      return
    }
    const guestId = Number(msg.id)
    if (!Number.isFinite(guestId) || typeof msg.json !== 'string') return
    const hostId = nextHostRequest++
    route.set(hostId, guestId)
    sim.postMessage({
      type: 'command',
      json: attribute(msg.json, guestPlayer),
      requestId: hostId,
      deadlineAt: Date.now() + COMMAND_DEADLINE_MS,
    })
  }
  const restore = () => {
    sim.onmessage = previous
    channel.onMessage = null
    channel.onClose = null
  }
  channel.onClose = restore
  return { close: restore }
}

/** Set the `player` of a command JSON, leaving anything unparsable as it was. */
function attribute(json: string, player: string): string {
  try {
    const value = JSON.parse(json) as Record<string, unknown>
    if (!value || typeof value !== 'object' || Array.isArray(value)) return json
    value.player = player
    return JSON.stringify(value)
  } catch {
    return json
  }
}

export interface GuestRelay {
  /** Send a command JSON to the host; returns the request id it will answer with. */
  sendCommand(json: string): number
  /** Ask the host for a full frame, for a guest that has no base yet. */
  requestFullFrame(): void
  close(): void
}

/** Guest side: receive frames and outcomes, send commands to the host. */
export function guestPeerRoom(channel: Channel, sink: GuestSink): GuestRelay {
  let nextRequest = 1
  channel.onMessage = (data) => {
    const d = decodeMessage(data)
    if (!d) return
    if (d.kind === MsgKind.Frame) {
      sink.onFrame(decodeFrame(d.payload))
    } else if (d.kind === MsgKind.Hello) {
      sink.onHello?.(decoder.decode(d.payload))
    } else if (d.kind === MsgKind.Outcome) {
      try {
        sink.onOutcome(JSON.parse(decoder.decode(d.payload)))
      } catch {
        // A malformed outcome is dropped; the frame stream is unaffected.
      }
    }
  }
  channel.onClose = () => sink.onClosed?.()
  return {
    sendCommand(json: string): number {
      const id = nextRequest++
      channel.send(encodeMessage(MsgKind.Command, text.encode(JSON.stringify({ id, json }))))
      return id
    },
    requestFullFrame() {
      channel.send(encodeMessage(MsgKind.FullFrame, new Uint8Array(0)))
    },
    close() {
      channel.onMessage = null
      channel.onClose = null
    },
  }
}

/** Adapt a connected `Peer` to the channel the relays use. */
export function channelFromPeer(peer: Peer): Channel {
  const channel: Channel = {
    send: (data) => peer.send(data),
    onMessage: null,
    onClose: null,
  }
  peer.onMessage = (data) => channel.onMessage?.(data)
  peer.onClose = () => channel.onClose?.()
  return channel
}
