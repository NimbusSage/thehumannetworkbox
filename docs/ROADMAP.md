# Roadmap: what is left

This fork is playable now. What remains, in the order we plan to do it.
Context note: the art slice is deliberately last, and we compress the
conversation before it, because art needs many screenshot iterations.

## Done (high level)

- NetworkBox civ layer: six organisations, relations (incl. merge),
  collaboration, contracts, infrastructure and site upgrades, power and
  bandwidth gating, connectivity growth, network tiers, undersea cables.
- Multiplayer: rooms with Argon2 passwords, tokens, per-player sight filter
  and entity fog, no-token gate, chat, renaming, host-only god tools.
- Theme: 45-era signal ladder with stable ids, machine-cult religion words,
  brand assets (mark, icons, OG cover and card), field guide, dock words,
  onboarding copy, map overlays (routes, served-town badges, coverage rings).
- Fixes: act cooldowns and real-money transfers, building-ownership check,
  shared-town split, spectrum minting, salt-curing overflow, refound rules,
  web frame merger dropping new fields.
- Docs: `NETWORKBOX.md`, `LORE.md`, `BRAND.md`, `MULTIPLAYER.md`,
  `UPSTREAM.md`, `PLAYING.md`.

## World art slice (mostly done)

- [x] Network building art: every catalog kind has its own sprite (theme
  commit), including subsea landings, satellite ground sites and the
  hyperscale campus.
- [x] Dock and tool icons: the base game's pixel sprite set already covers
  the five dock tabs and every tool (the tab icons show in the armed-tool
  slot); no new art needed.
- [x] Temple/console visuals: the interior is now a console room - signal
  console, beacons, oracle core, terminal rows and power cores on a slate
  palette (`art(web): the temple becomes a console room`).
- [x] Map detail: packet routes with moving packets, served-town signal
  badges, reach rings, and now an orbital trail behind satellites at close
  zoom.
- Remaining: a look pass over the drawn network buildings with an artist's
  eye; verify with the buildings test and a browser screenshot.

## Then

- [x] Translations: the 39 themed era names are now translated in every
  locale (was English fallback outside English and Japanese), and the two
  drifted cult names (daemonism, the One Model) follow the machine-cult
  English in all of them.
- Desktop multiplayer: the WebRTC transport foundation is built (manual
  signaling, data channel, a relay that carries frames, commands, outcomes
  and the guest's identity; see `docs/PLAN-WEBRTC.md`). Still open: wiring it
  into `useSimulation`, the offer/answer UI, an optional TURN relay, and the
  desktop test suite (needs `pnpm install` in `apps/desktop`).
- Balance and human playtest: pacing, prices, panel density, mobile layout,
  contract tuning.
- [x] Terrain fog: a member now gets `tiles`, `biomes` and `depth_map`
  zeroed outside their seen and explored circles. Still shared: structure,
  roads, fertility, hazard and the lineage maps.

## Known limits (documented, not bugs)

- One world per server process; a room is a gate.
- No TLS or relay in the repo; the host operator provides reach.
- The sky layer is a stand-in derived from ground sites.
- Space-link delay is a modelled number, not a per-packet delay.
