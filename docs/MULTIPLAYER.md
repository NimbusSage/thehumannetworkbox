# Multiplayer: links, NAT and the desktop app

## What works today

The host runs `simulation-rs` with rooms on and shares a link:

```
THB_ROOMS=1 THB_SANDBOX=1 BIND_HOST=0.0.0.0 PORT=8000 simulation-rs
```

```
<web app address>?room=ABC123&host=<host>:8000
```

- A room is a code, an optional password and a per-player token.
- The server rewrites the `player` field from the token, so a client cannot
  act as another player.
- With rooms on, a socket or snapshot with no valid token gets nothing.
- **Fog of war** is on by default and applies to everyone, the host included:
  each player gets only the terrain and entities their own network has seen or
  explored. The host can turn it off for the whole room (in the network panel,
  or `POST /room/fog` with the host token and `{"fog":false}`), and then every
  player gets the full frame. The room token gate stays on either way.
- **Allies, trade partners and merged networks share one map**: their sight
  circles count as yours for both fog and terrain. An ally's tower reveals
  ground for you, and yours for them. Rivals never share.

**The catch is reachability.** The default bind is `127.0.0.1`, so only the
same machine can connect. Friends need an address they can reach
(`BIND_HOST=<LAN or overlay IP>`), and the host's router must allow the port
unless both sides are on the same network or an overlay.

**A desktop wrinkle.** The desktop renderer is not a web page a friend can
open, so `buildRoomLink` now returns just the room query (`?room=…&host=…`)
when the host is not in a real web page. Friends append it to the web app
they use. The desktop app would need an explicit "allow friends" setting
before it binds anything but loopback.

## Option A: an overlay network (works now, no code)

Tailscale, ZeroTier or a WireGuard mesh give every player a private IP, so
the host binds that address and friends connect with no port forwarding.

- **Pros:** encrypted transport (WireGuard), NAT traversal handled, works
  today with `BIND_HOST=100.x.y.z` (Tailscale) or `10.x` (ZeroTier).
- **Cons:** every player installs an app and joins a network. Direct
  connections are fast; when a direct path fails the provider relays
  (Tailscale DERP, ZeroTier relays), which adds latency.
- **Verdict:** the honest, robust choice for now. Do not build a VPN into
  the app: WireGuard needs elevated rights and a peer endpoint, and
  ZeroTier/Tailscale bring accounts and a control plane.

## Option B: a built-in relay (recommended next)

The host makes an **outbound** connection to a relay, so no inbound port is
ever needed. The room link points at the relay, and players connect there.

```
player ──wss──▶ relay ◀──wss── host
```

- The relay is a dumb byte forwarder keyed by room code + a per-room
  secret. It needs a public address and a TLS certificate.
- **Security:** keep the room token. Put a room key in the URL fragment
  (`#k=…`), which browsers never send to the server, and encrypt frames
  end-to-end (ChaCha20-Poly1305 or AES-GCM). The relay then forwards bytes
  it cannot read. The host's link generation and the client's join code
  are the only places the key lives.
- **Cost:** bandwidth is the bill. Frames are ~300 KB full and smaller as
  deltas, gzipped, at the sim's frame rate; a handful of friends is cheap.
- **Implementation shape:** a `--relay` mode in the same binary (or a
  small separate service), a host dial-out client in the server, and a
  room-link builder that points at the relay. The desktop app gets a
  simple "Allow friends" switch.

## Option C: WebRTC

Peer-to-peer data channels with STUN and a TURN fallback would give the
best of both (direct when possible, relay when not), but it needs a
signalling service, TURN servers, and wrapping the existing WebSocket
protocol in data channels. That is a large change; revisit only if the
relay becomes a bottleneck or players ask for the browser-to-browser case.

## Recommendation

1. **Now:** document and support the overlay path (Option A), fix the bind
   and link issues above, and keep the default on loopback.
2. **Next:** build the relay (Option B) with end-to-end encryption, so
   players never think about ports and the relay cannot read the world.
3. **Later, if needed:** WebRTC (Option C).

## Security checklist for any host

- Keep `BIND_HOST` on loopback unless rooms are on and the network is trusted.
- Always run rooms with a password until open rooms are understood.
- For a public address, terminate TLS (a reverse proxy or the relay).
- The room link is a capability: anyone with it and the password can join.
