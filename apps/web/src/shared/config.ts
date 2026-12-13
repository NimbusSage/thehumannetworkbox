function readRuntimeOverride(): string | null {
  if (typeof window === 'undefined' || !window.thbDesktop) return null
  try {
    const params = new URLSearchParams(window.location.search)
    const api = params.get('api')
    const candidate = api?.trim() ?? ''
    if (/^(?:localhost|127\.0\.0\.1|\[::1\]):\d+$/.test(candidate)) return candidate
  } catch {
    /* file:// without search support, ignore */
  }
  return null
}

/**
 * The desktop app's per-launch secret for the local sim, passed in the renderer URL. The sim requires it
 * on mutating requests from this `file://` page (whose `Origin: null` any sandboxed iframe shares).
 */
function readCommandToken(): string | null {
  if (typeof window === 'undefined' || !window.thbDesktop) return null
  try {
    return new URLSearchParams(window.location.search).get('token')?.trim() || null
  } catch {
    return null
  }
}

const COMMAND_TOKEN = readCommandToken()

/** Headers for the local sim's mutating routes (`/command`, `POST /runtime`, `/save`). */
export function sandboxHeaders(extra: Record<string, string> = {}): Record<string, string> {
  return COMMAND_TOKEN ? { ...extra, 'x-thb-token': COMMAND_TOKEN } : extra
}

function readRoomHostOverride(): string | null {
  if (typeof window === 'undefined') return null
  try {
    const params = new URLSearchParams(window.location.search)
    const host = params.get('host')?.trim() ?? ''
    // A room link may point at a public host name or an IP, always with
    // a port and no scheme or path. We keep the same plain shape here
    // so a link cannot smuggle a strange URL into the page.
    if (/^[A-Za-z0-9.-]+:\d{1,5}$/.test(host)) {
      const port = Number(host.slice(host.lastIndexOf(':') + 1))
      if (Number.isInteger(port) && port >= 1 && port <= 65535) return host
    }
  } catch {
    /* no search support, ignore */
  }
  return null
}

const ROOM_HOST = readRoomHostOverride()
const ROOM_CODE = (() => {
  if (typeof window === 'undefined') return null
  try {
    const code = new URLSearchParams(window.location.search).get('room')?.trim().toUpperCase() ?? ''
    return /^[A-Za-z0-9]{4,12}$/.test(code) ? code : null
  } catch {
    return null
  }
})()

/** True when this page was opened from a room link (`?room=...&host=...`). */
export const IS_ROOM_LINK = ROOM_HOST !== null && ROOM_CODE !== null

export const ROOM_LINK_HOST = ROOM_HOST

export const ROOM_LINK_CODE = ROOM_CODE

const RAW_BASE = (ROOM_HOST ?? readRuntimeOverride() ?? '127.0.0.1:8000')
  .replace(/^https?:\/\//, '')
  .replace(/^wss?:\/\//, '')
  .replace(/\/$/, '')

const isLocal =
  /^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.)/.test(
    RAW_BASE,
  ) || /(^|\.)(local|lan)(:|$)/i.test(RAW_BASE)
const httpScheme = isLocal ? 'http' : 'https'
const wsScheme = isLocal ? 'ws' : 'wss'

export const API_BASE = `${httpScheme}://${RAW_BASE}`
export const WS_BASE = `${wsScheme}://${RAW_BASE}`
export const IS_LOCAL_SERVER = isLocal
