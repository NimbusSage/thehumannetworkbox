// A peer-to-peer data channel between two players, with manual signaling:
// no signaling server and no relay. The host makes an offer, the guest
// answers, and both paste one short string (see ./signaling). ICE gathering
// finishes before the signal is handed over, so every candidate is inside
// the SDP and nothing else needs exchanging.
//
// The channel is the transport for room messages (world frames one way,
// commands the other). It is DTLS-encrypted by WebRTC itself. With no ICE
// servers configured it uses host candidates only, which is enough on a LAN
// or an overlay network; a STUN server can be passed for the open internet,
// and a TURN server would be needed when a direct path is impossible.

import { decodeSignal, encodeSignal, type SignalType } from './signaling'

export type PeerRole = 'host' | 'guest'
export type PeerState = 'new' | 'connecting' | 'open' | 'closed' | 'failed'

export interface PeerOptions {
  role: PeerRole
  onMessage: (data: Uint8Array) => void
  onState?: (state: PeerState) => void
  /** STUN/TURN servers; empty (the default) means host candidates only. */
  iceServers?: RTCIceServer[]
  /** How long to wait for ICE gathering before handing over what we have. */
  iceTimeoutMs?: number
  /** For tests: build the connection without a browser. */
  rtc?: (config: RTCConfiguration) => RTCPeerConnection
}

export interface Peer {
  /** Host only: the offer to send to the guest. */
  createOffer(): Promise<string>
  /** Guest only: take the host's offer, return the answer to send back. */
  acceptOffer(offer: string): Promise<string>
  /** Host only: finish once the guest's answer arrives. */
  acceptAnswer(answer: string): Promise<void>
  /** Resolves once the data channel is open. */
  opened(): Promise<void>
  /** Send bytes over the channel; false when it is not open yet. */
  send(data: Uint8Array<ArrayBuffer>): boolean
  state(): PeerState
  close(): void
  /** Bytes from the friend; set by the relay that consumes them. */
  onMessage: ((data: Uint8Array) => void) | null
  /** The channel closed; set by whoever needs to know. */
  onClose: (() => void) | null
}

const CHANNEL = 'networkbox'
const DEFAULT_ICE_TIMEOUT_MS = 8000

/** Wait until ICE gathering is done (or the timeout passes). */
export function iceComplete(pc: RTCPeerConnection, timeoutMs: number): Promise<void> {
  if (pc.iceGatheringState === 'complete') return Promise.resolve()
  return new Promise((resolve) => {
    let done = false
    const finish = () => {
      if (done) return
      done = true
      pc.removeEventListener('icegatheringstatechange', check)
      resolve()
    }
    const check = () => {
      if (pc.iceGatheringState === 'complete') finish()
    }
    pc.addEventListener('icegatheringstatechange', check)
    setTimeout(finish, timeoutMs)
  })
}

/** Read a data-channel message as bytes, whatever the browser hands over. */
export function asBytes(data: unknown): Uint8Array | null {
  if (data instanceof Uint8Array) return data
  if (data instanceof ArrayBuffer) return new Uint8Array(data)
  if (typeof data === 'string') return new TextEncoder().encode(data)
  return null
}

export function createPeer(options: PeerOptions): Peer {
  const { role, onState } = options
  const make = options.rtc ?? ((config: RTCConfiguration) => new RTCPeerConnection(config))
  const pc = make({ iceServers: options.iceServers ?? [] })
  const iceTimeoutMs = options.iceTimeoutMs ?? DEFAULT_ICE_TIMEOUT_MS
  let channel: RTCDataChannel | null = null
  let state: PeerState = 'new'
  let openedOnce = false
  let resolveOpened!: () => void
  const opened = new Promise<void>((resolve) => {
    resolveOpened = () => {
      if (openedOnce) return
      openedOnce = true
      resolve()
    }
  })
  const api: Peer = {
    createOffer,
    acceptOffer,
    acceptAnswer,
    send,
    state: () => state,
    opened: () => opened,
    close,
    onMessage: options.onMessage,
    onClose: null,
  }

  const setState = (next: PeerState) => {
    if (state === next) return
    state = next
    onState?.(next)
  }

  const wire = (dc: RTCDataChannel) => {
    channel = dc
    dc.binaryType = 'arraybuffer'
    dc.onopen = () => {
      setState('open')
      resolveOpened()
    }
    dc.onclose = () => {
      setState('closed')
      api.onClose?.()
    }
    dc.onmessage = (event: MessageEvent) => {
      const bytes = asBytes(event.data)
      if (bytes) api.onMessage?.(bytes)
    }
  }

  pc.onconnectionstatechange = () => {
    switch (pc.connectionState) {
      case 'connected':
        setState('open')
        resolveOpened()
        break
      case 'connecting':
        setState('connecting')
        break
      case 'failed':
        setState('failed')
        break
      case 'disconnected':
      case 'closed':
        setState('closed')
        break
    }
  }
  if (role === 'host') {
    wire(pc.createDataChannel(CHANNEL, { ordered: true }))
  } else {
    pc.ondatachannel = (event) => wire(event.channel)
  }

  const localSignal = async (type: SignalType): Promise<string> => {
    await iceComplete(pc, iceTimeoutMs)
    const sdp = pc.localDescription?.sdp
    if (!sdp) throw new Error('no local description to share')
    return encodeSignal({ type, sdp })
  }

  const readSignal = (text: string, want: SignalType) => {
    const signal = decodeSignal(text)
    if (!signal || signal.type !== want) throw new Error(`not an ${want} link`)
    return signal.sdp
  }

  async function createOffer(): Promise<string> {
    if (role !== 'host') throw new Error('only the host makes an offer')
    await pc.setLocalDescription(await pc.createOffer())
    return localSignal('offer')
  }
  async function acceptOffer(offer: string): Promise<string> {
    if (role !== 'guest') throw new Error('only a guest takes an offer')
    await pc.setRemoteDescription({ type: 'offer', sdp: readSignal(offer, 'offer') })
    await pc.setLocalDescription(await pc.createAnswer())
    return localSignal('answer')
  }
  async function acceptAnswer(answer: string): Promise<void> {
    if (role !== 'host') throw new Error('only the host takes an answer')
    await pc.setRemoteDescription({ type: 'answer', sdp: readSignal(answer, 'answer') })
  }
  function send(data: Uint8Array<ArrayBuffer>): boolean {
    if (!channel || channel.readyState !== 'open') return false
    channel.send(data)
    return true
  }
  function close(): void {
    channel?.close()
    pc.close()
    setState('closed')
  }
  return api
}
