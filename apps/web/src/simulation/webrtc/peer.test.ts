import { describe, expect, it } from 'vitest'
import { asBytes, createPeer, type PeerState } from './peer'
import { decodeSignal } from './signaling'

/** A data channel that can be opened and fed messages by the test. */
class FakeChannel {
  readyState = 'connecting'
  binaryType = ''
  sent: unknown[] = []
  onopen: (() => void) | null = null
  onclose: (() => void) | null = null
  onmessage: ((e: MessageEvent) => void) | null = null
  send(data: unknown) {
    this.sent.push(data)
  }
  close() {
    this.readyState = 'closed'
    this.onclose?.()
  }
  open() {
    this.readyState = 'open'
    this.onopen?.()
  }
  deliver(data: unknown) {
    this.onmessage?.({ data } as MessageEvent)
  }
}

/** The slice of RTCPeerConnection the peer uses. */
class FakePc {
  iceGatheringState = 'complete'
  connectionState = 'new'
  localDescription: { type: string; sdp: string } | null = null
  remoteDescription: { type: string; sdp: string } | null = null
  onconnectionstatechange: (() => void) | null = null
  ondatachannel: ((e: { channel: FakeChannel }) => void) | null = null
  channels: FakeChannel[] = []
  async createOffer() {
    return { type: 'offer', sdp: 'offer-sdp' }
  }
  async createAnswer() {
    return { type: 'answer', sdp: 'answer-sdp' }
  }
  async setLocalDescription(d: { type: string; sdp: string }) {
    this.localDescription = d
  }
  async setRemoteDescription(d: { type: string; sdp: string }) {
    this.remoteDescription = d
  }
  createDataChannel() {
    const c = new FakeChannel()
    this.channels.push(c)
    return c
  }
  addEventListener() {}
  removeEventListener() {}
  close() {
    this.connectionState = 'closed'
  }
}

function pair() {
  const pcs: FakePc[] = []
  const rtc = () => {
    const pc = new FakePc()
    pcs.push(pc)
    return pc as unknown as RTCPeerConnection
  }
  const hostStates: PeerState[] = []
  const guestStates: PeerState[] = []
  const hostGot: Uint8Array[] = []
  const guestGot: Uint8Array[] = []
  const host = createPeer({ role: 'host', rtc, onMessage: (d) => hostGot.push(d), onState: (s) => hostStates.push(s) })
  const guest = createPeer({ role: 'guest', rtc, onMessage: (d) => guestGot.push(d), onState: (s) => guestStates.push(s) })
  return { host, guest, pcs, hostStates, guestStates, hostGot, guestGot }
}

describe('a peer-to-peer data channel', () => {
  it('connects host and guest through a pasted offer and answer', async () => {
    const { host, guest, pcs } = pair()
    const offer = await host.createOffer()
    expect(decodeSignal(offer)).toEqual({ type: 'offer', sdp: 'offer-sdp' })
    const answer = await guest.acceptOffer(offer)
    expect(decodeSignal(answer)).toEqual({ type: 'answer', sdp: 'answer-sdp' })
    await host.acceptAnswer(answer)
    const [hostPc, guestPc] = pcs as FakePc[]
    expect(guestPc!.remoteDescription).toEqual({ type: 'offer', sdp: 'offer-sdp' })
    expect(hostPc!.remoteDescription).toEqual({ type: 'answer', sdp: 'answer-sdp' })
  })

  it('sends only once the channel is open, and reports the state', async () => {
    const { host, hostStates, pcs } = pair()
    await host.createOffer()
    const channel = (pcs[0] as FakePc).channels[0]!
    expect(host.send(new Uint8Array([1, 2]))).toBe(false)
    channel.open()
    expect(hostStates).toContain('open')
    expect(host.send(new Uint8Array([1, 2]))).toBe(true)
    expect(channel.sent).toEqual([new Uint8Array([1, 2])])
  })

  it('resolves opened only once the channel opens', async () => {
    const { host, pcs } = pair()
    await host.createOffer()
    let opened = false
    void host.opened().then(() => (opened = true))
    await Promise.resolve()
    expect(opened).toBe(false)
    ;(pcs[0] as FakePc).channels[0]!.open()
    await Promise.resolve()
    expect(opened).toBe(true)
  })

  it('hands messages up as bytes', async () => {
    const { guest, guestGot, pcs } = pair()
    // The guest wires the channel the host opens.
    const guestPc = pcs[1] as FakePc
    const channel = new FakeChannel()
    guestPc.ondatachannel?.({ channel })
    channel.deliver(new Uint8Array([9, 8]).buffer)
    channel.deliver('hi')
    expect(guestGot[0]).toEqual(new Uint8Array([9, 8]))
    expect(guestGot[1]).toEqual(new TextEncoder().encode('hi'))
    expect(guest.state()).toBe('new')
  })

  it('refuses a signal of the wrong kind or role', async () => {
    const { host, guest } = pair()
    const offer = await host.createOffer()
    await expect(host.acceptOffer(offer)).rejects.toThrow()
    await expect(guest.acceptOffer('garbage')).rejects.toThrow()
    await expect(guest.acceptAnswer('garbage')).rejects.toThrow()
  })
})

describe('asBytes', () => {
  it('reads the shapes a data channel can deliver', () => {
    expect(asBytes(new Uint8Array([1]))).toEqual(new Uint8Array([1]))
    expect(asBytes(new Uint8Array([1]).buffer)).toEqual(new Uint8Array([1]))
    expect(asBytes('ab')).toEqual(new TextEncoder().encode('ab'))
    expect(asBytes({})).toBeNull()
  })
})
