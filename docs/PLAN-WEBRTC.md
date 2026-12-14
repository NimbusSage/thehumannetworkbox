# Plan: WebRTC multiplayer + shared fog

## Slice A - shared sight and a host fog switch (server + web)
- [x] Room stores `fog: bool` (default on). Set at creation and by a host-only
      endpoint; the host can turn it off globally.
- [x] When fog is on it applies to everyone, host included. When off, no
      filtering at all (but the room token gate stays).
- [x] A player's sight is their own companies **plus** companies tied to them
      by a friendly relation (ally, trade pact, merge): one shared map.
- [x] Keep `seen`/`explored` circles for that whole set, and update the web
      fog overlay to draw them, so client fog and sent terrain agree.
- [x] Tests: transport (shared sight, host fog), room (setting), web fog.

## Slice B - WebRTC transport (web/desktop renderer)
- [ ] A transport interface the game loop already speaks (frames in,
      commands out), with the WebSocket as one implementation.
- [ ] An RTCDataChannel implementation with manual signaling (offer/answer
      exchanged as links, non-trickle ICE) so no relay is needed.
- [ ] Host runs the sim in the browser (the wasm sim already runs locally);
      guests send commands and receive frames over the channel.
- [ ] Pure parts unit-tested (signaling encode/decode, channel state); the
      real connection cannot be checked in this sandbox (no two peers, no
      electron), which will be stated plainly.

## Known limits to keep documented
- No relay, no TURN: peers need a path (LAN or an overlay).
- The desktop app is Electron with a Node sim process; the renderer is the
  web app, so the channel code lives in the web app and works in both.
