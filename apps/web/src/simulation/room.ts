// Room link helpers for slice 3 multiplayer.
//
// A friend link looks like:
//   https://your-game-host/?room=ABC123&host=127.0.0.1:8000
// The `host` value is the game server address (hostname:port). We only
// accept a plain hostname or IP with a port, with no scheme and no
// path. This keeps a shared link from pointing the browser at a
// strange URL. Loopback and private addresses work for a test on one
// network. A public host name works too, and then the link is secure
// (https) when the page is secure.
//
// The room token proves who you are. We keep it in session storage,
// so it dies when the tab closes. We never put it in the link.

export interface RoomLink {
  code: string
  host: string
}

const SESSION_KEY = 'thb-room-session'
const CODE_PATTERN = /^[A-Za-z0-9]{4,12}$/
const HOST_PATTERN = /^[A-Za-z0-9.-]+:\d{1,5}$/

export interface RoomSession {
  code: string
  host: string
  player: string
  token: string
  host_role: boolean
  /** The room's fog setting as last known; the host can change it. */
  fog?: boolean
}

/**
 * Read a pasted room link into its parts: a full URL with `?room=..&host=..`,
 * a bare query, or `CODE@host:port`. Null when it is not one.
 */
export function parseJoinInput(text: string): { code: string; host: string } | null {
  const s = text.trim()
  if (!s) return null
  let code = ''
  let host = ''
  const at = s.lastIndexOf('@')
  if (at >= 0) {
    code = s.slice(0, at)
    host = s.slice(at + 1)
  } else {
    try {
      const query = s.includes('?') ? s.slice(s.indexOf('?') + 1) : s
      const params = new URLSearchParams(query)
      code = params.get('room') ?? ''
      host = params.get('host') ?? ''
    } catch {
      return null
    }
  }
  code = code.trim().toUpperCase()
  host = host.trim()
  if (!CODE_PATTERN.test(code) || !HOST_PATTERN.test(host)) return null
  return { code, host }
}

export function parseRoomParams(search: string): RoomLink | null {
  try {
    const params = new URLSearchParams(search)
    const code = params.get('room')?.trim().toUpperCase() ?? ''
    const host = params.get('host')?.trim() ?? ''
    if (!CODE_PATTERN.test(code)) return null
    if (!HOST_PATTERN.test(host)) return null
    const port = Number(host.slice(host.lastIndexOf(':') + 1))
    if (!Number.isInteger(port) || port < 1 || port > 65535) return null
    return { code, host }
  } catch {
    return null
  }
}

export function roomLinkFromLocation(): RoomLink | null {
  if (typeof window === 'undefined') return null
  return parseRoomParams(window.location.search)
}

export function readRoomSession(): RoomSession | null {
  try {
    const raw = window.sessionStorage.getItem(SESSION_KEY)
    if (!raw) return null
    const value = JSON.parse(raw) as Partial<RoomSession>
    if (
      typeof value.code === 'string' &&
      typeof value.host === 'string' &&
      typeof value.player === 'string' &&
      typeof value.token === 'string' &&
      value.token.length > 0 &&
      CODE_PATTERN.test(value.code) &&
      HOST_PATTERN.test(value.host)
    ) {
      return {
        code: value.code,
        host: value.host,
        player: value.player,
        token: value.token,
        host_role: value.host_role === true,
      }
    }
  } catch {
    /* storage can fail; fall through */
  }
  return null
}

export function saveRoomSession(session: RoomSession): void {
  try {
    window.sessionStorage.setItem(SESSION_KEY, JSON.stringify(session))
  } catch {
    /* storage can fail; the room still works this page load */
  }
}

export function clearRoomSession(): void {
  try {
    window.sessionStorage.removeItem(SESSION_KEY)
  } catch {
    /* storage can fail */
  }
}

export function roomHeaders(extra: Record<string, string> = {}): Record<string, string> {
  const session = readRoomSession()
  return session ? { ...extra, 'x-room-token': session.token } : extra
}

function roomBase(host: string): string {
  // Plain http for a machine on your own network or a private overlay
  // (LAN ranges, Tailscale's 100.64/10, mDNS names); https for a public
  // host name, which is what a real deployment would use.
  const name = host.slice(0, host.lastIndexOf(':'))
  const isLocal =
    /^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.)/.test(name) ||
    /(^|\.)(local|lan)$/i.test(name) ||
    name.toLowerCase().endsWith('.home.arpa')
  const scheme = isLocal ? 'http' : 'https'
  return `${scheme}://${host}`
}

interface RoomReply {
  ok: boolean
  room?: string
  player?: string
  token?: string
  host?: boolean
  error?: string
  needs_password?: boolean
}

async function roomPost(host: string, path: string, body: object): Promise<RoomReply> {
  const res = await fetch(`${roomBase(host)}${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  })
  const reply = (await res.json().catch(() => ({}))) as RoomReply
  return { ...reply, ok: reply.ok === true && res.ok }
}

export async function createRoom(
  host: string,
  password?: string,
  fog = true,
): Promise<{ session: RoomSession } | { error: string }> {
  try {
    const reply = await roomPost(host, '/room', {
      password: password?.trim() || undefined,
      fog,
    })
    if (!reply.ok || !reply.room || !reply.player || !reply.token) {
      return { error: reply.error ?? 'Could not make a room. Is the host running with THB_ROOMS=1?' }
    }
    const session: RoomSession = {
      code: reply.room,
      host,
      player: reply.player,
      token: reply.token,
      host_role: true,
      fog,
    }
    saveRoomSession(session)
    return { session }
  } catch {
    return { error: 'Could not reach the host. Check the host address and port.' }
  }
}

/**
 * Turn fog on or off for the whole room (host token only). Returns the new
 * setting the server reports, or null when the request failed.
 */
export async function setRoomFog(
  host: string,
  token: string,
  fog: boolean,
): Promise<boolean | null> {
  try {
    const res = await fetch(`${roomBase(host)}/room/fog`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'x-room-token': token },
      body: JSON.stringify({ fog }),
    })
    const reply = (await res.json().catch(() => ({}))) as { ok?: boolean; fog?: boolean }
    return reply.ok === true && typeof reply.fog === 'boolean' ? reply.fog : null
  } catch {
    return null
  }
}

export async function joinRoom(
  code: string,
  host: string,
  password?: string,
): Promise<{ session: RoomSession } | { error: string; needsPassword?: boolean }> {
  try {
    const reply = await roomPost(host, '/room/join', {
      code: code.trim().toUpperCase(),
      password: password?.trim() || undefined,
    })
    if (!reply.ok || !reply.room || !reply.player || !reply.token) {
      return {
        error: reply.error ?? 'Could not join that room.',
        needsPassword: reply.needs_password === true,
      }
    }
    const session: RoomSession = {
      code: reply.room,
      host,
      player: reply.player,
      token: reply.token,
      host_role: reply.host === true,
    }
    saveRoomSession(session)
    return { session }
  } catch {
    return { error: 'Could not reach the host. Check the host address and port.' }
  }
}

export function buildRoomLink(code: string, host: string): string {
  // The page part of the link is only shareable when the host plays in a
  // real web page. Inside the desktop app (file:// or app://) the page
  // address means nothing to a friend, so the link is the room query
  // alone, to append to whatever web app the friends use.
  const here = typeof window === 'undefined' ? '' : (window.location.href.split('?')[0] ?? '')
  const base = /^https?:/i.test(here) ? here : ''
  return `${base}?room=${encodeURIComponent(code.trim().toUpperCase())}&host=${encodeURIComponent(host)}`
}
