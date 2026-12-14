# Plan: WebRTC multiplayer + shared fog

## Slice A - shared sight and a host fog switch (done)
- [x] Room stores `fog: bool` (default on). Set at creation and by a host-only
      endpoint (`POST /room/fog`); the host can turn it off globally.
- [x] When fog is on it applies to everyone, host included. When off, no
      filtering at all (the room token gate stays).
- [x] A player's sight is their own companies **plus** companies tied to them
      by a friendly relation (ally, trade pact, merge), one hop only: one
      shared map.
- [x] `seen`/`explored` circles are kept for that whole set, and the web fog
      overlay draws the same set, so client fog and sent terrain agree.
- [x] Tests: transport (shared sight, terrain), room (fog setting), web.

## Slice B - WebRTC transport (foundation done, game wiring open)
Done in `apps/web/src/simulation/webrtc/`:
- [x] `signaling.ts`: pack an SDP offer/answer into one paste-able, URL-safe
      string. No signaling server.
- [x] `peer.ts`: `createPeer({ role })` over `RTCPeerConnection`, non-trickle
      ICE (wait for gathering), a reliable ordered data channel, state
      events. ICE servers default to none (host candidates: LAN or overlay);
      a STUN server can be passed, TURN would be needed behind a hard NAT.
- [x] `bridge.ts`: `hostPeerRoom` mirrors the host simulation's frames to the
      guest and runs guest commands on it (request ids translated so each
      answer reaches the right caller); `guestPeerRoom` is the other end.
- [x] Guest identity: the host tells the guest its player id and rewrites
      `player` on its commands, like the hosted room's token rewrite.
- [x] Tests with a fake `RTCPeerConnection`, a fake sim port and an in-memory
      channel pair. 15 passing.

Wired now:
- [x] Hook wiring: `useSimulation` gained `startPeer`/`stopPeer`. The host
      attaches the relay to its running local world (no restart); a guest
      switches to the wasm path with a peer-backed worker (`peer-worker.ts`),
      so its frames, commands, outcomes and identity all ride the channel.
- [x] The UI: the network panel has a Direct link section - host this world
      (show the offer, paste the answer) or join direct (paste the offer, show
      the answer back). Both wait for the channel to open before starting.

Checked against real Chrome: the handshake produces a real SDP offer and
answer, and our signaling round-trips them. The channel itself could not open
in this sandbox (no network interface, so ICE gathered no candidates); a live
two-machine game is still unchecked.

## Known limits to keep documented
- No relay, no TURN: peers need a path (LAN or an overlay).
- The desktop renderer is the web app, so the channel code works in both;
  `RTCPeerConnection` is Chromium's in Electron.
- A real connection cannot be checked in this sandbox (no second machine,
  no electron run).
