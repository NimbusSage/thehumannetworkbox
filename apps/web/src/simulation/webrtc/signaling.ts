// Manual signaling for a peer-to-peer room: an SDP offer or answer packed
// into one short, URL-safe string a player can paste to a friend. There is
// no signaling server: the host sends the offer, the guest sends back the
// answer, and both wait for ICE gathering to finish so every candidate is
// already inside the SDP (no trickle, nothing else to exchange).

export type SignalType = 'offer' | 'answer'

export interface Signal {
  type: SignalType
  sdp: string
}

const PREFIX = 'nb1.'

function toBase64Url(text: string): string {
  const bytes = new TextEncoder().encode(text)
  let binary = ''
  for (const b of bytes) binary += String.fromCharCode(b)
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

function fromBase64Url(text: string): string {
  const padded = text.replace(/-/g, '+').replace(/_/g, '/')
  const binary = atob(padded + '='.repeat((4 - (padded.length % 4)) % 4))
  const bytes = Uint8Array.from(binary, (c) => c.charCodeAt(0))
  return new TextDecoder().decode(bytes)
}

/** Pack an offer or answer into a paste-able string. */
export function encodeSignal(signal: Signal): string {
  return PREFIX + toBase64Url(JSON.stringify({ t: signal.type, s: signal.sdp }))
}

/** Read a pasted string back, or null when it is not one of ours. */
export function decodeSignal(text: string): Signal | null {
  const trimmed = text.trim()
  if (!trimmed.startsWith(PREFIX)) return null
  try {
    const value = JSON.parse(fromBase64Url(trimmed.slice(PREFIX.length))) as {
      t?: unknown
      s?: unknown
    }
    if ((value.t === 'offer' || value.t === 'answer') && typeof value.s === 'string' && value.s) {
      return { type: value.t, sdp: value.s }
    }
    return null
  } catch {
    return null
  }
}
