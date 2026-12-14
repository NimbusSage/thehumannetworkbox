// Joining a hosted world from the desktop app: the player pastes a room link
// (a full `...?room=CODE&host=host:port` URL, or `CODE@host:port`) and the
// renderer is loaded pointed at that host instead of the local simulation.

export interface JoinTarget {
  room: string
  host: string
}

const CODE = /^[A-Za-z0-9]{4,12}$/
const HOST = /^[A-Za-z0-9.-]+:\d{1,5}$/
// The same private ranges apps/web/src/shared/config.ts treats as plain http.
const LOCAL_HOST =
  /^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.)/

function validHost(host: string): boolean {
  if (!HOST.test(host)) return false
  const port = Number(host.slice(host.lastIndexOf(":") + 1))
  return Number.isInteger(port) && port >= 1 && port <= 65535
}

/** Parse a pasted room link into its parts, or null when it is not one. */
export function parseJoinLink(input: string | null | undefined): JoinTarget | null {
  const text = (input ?? "").trim()
  if (!text) return null
  let room = ""
  let host = ""
  const at = text.lastIndexOf("@")
  if (at >= 0) {
    room = text.slice(0, at)
    host = text.slice(at + 1)
  } else {
    try {
      const url = new URL(text)
      room = url.searchParams.get("room") ?? ""
      host = url.searchParams.get("host") ?? ""
    } catch {
      return null
    }
  }
  room = room.trim().toUpperCase()
  host = host.trim()
  if (!CODE.test(room) || !validHost(host)) return null
  return { room, host }
}

/** The stored form: `CODE@host:port`, or null. */
export function normalizeJoinLink(input: string | null | undefined): string | null {
  const target = parseJoinLink(input)
  return target ? `${target.room}@${target.host}` : null
}

/**
 * The origins a joined host needs in the renderer's connect-src, beside the
 * loopback ones. Empty for an invalid host, so a bad link cannot widen the
 * policy.
 */
export function joinOrigins(host: string | null | undefined): string[] {
  const text = (host ?? "").trim()
  if (!validHost(text)) return []
  const local = LOCAL_HOST.test(text) || /(^|\.)(local|lan)(:|$)/i.test(text)
  return local ? [`http://${text}`, `ws://${text}`] : [`https://${text}`, `wss://${text}`]
}

/** The renderer query that points the web app at a joined room. */
export function joinQuery(stored: string | null | undefined): Record<string, string> {
  const target = parseJoinLink(stored)
  return target ? { room: target.room, host: target.host } : {}
}
