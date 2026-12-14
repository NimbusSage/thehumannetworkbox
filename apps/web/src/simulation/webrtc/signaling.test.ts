import { describe, expect, it } from 'vitest'
import { decodeSignal, encodeSignal } from './signaling'

describe('manual signaling', () => {
  const offer = {
    type: 'offer' as const,
    sdp: 'v=0\r\no=- 4611731400430051336 2 IN IP4 127.0.0.1\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n',
  }

  it('round-trips an offer and an answer', () => {
    expect(decodeSignal(encodeSignal(offer))).toEqual(offer)
    expect(decodeSignal(encodeSignal({ type: 'answer', sdp: 'a=answer' }))).toEqual({
      type: 'answer',
      sdp: 'a=answer',
    })
  })

  it('is URL-safe and one line, so it fits in a link or a chat message', () => {
    const packed = encodeSignal(offer)
    expect(packed).toMatch(/^nb1\.[A-Za-z0-9_-]+$/)
    expect(packed).not.toContain('\n')
  })

  it('rejects anything that is not one of ours', () => {
    expect(decodeSignal('hello')).toBeNull()
    expect(decodeSignal('nb1.not-base64!!')).toBeNull()
    expect(decodeSignal('nb1.')).toBeNull()
    // Right prefix and base64, but the wrong shape inside.
    expect(decodeSignal(encodeSignal(offer).replace('nb1.', 'nb1.'))).toEqual(offer)
    const wrong = 'nb1.' + btoa(JSON.stringify({ t: 'candidate', s: 'x' })).replace(/=+$/, '')
    expect(decodeSignal(wrong)).toBeNull()
  })

  it('ignores surrounding whitespace', () => {
    expect(decodeSignal(`  ${encodeSignal(offer)}\n`)).toEqual(offer)
  })
})
