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

## Next: world art slice (after compression)

- Network building art: the remaining catalog kinds, a look pass over the
  five already drawn.
- Dock and tool icons: pixel art for the five dock tabs and the most used
  tools.
- Temple/console visuals: the signal-cult interior look (currently the base
  game's earthy altar and candles).
- Map detail: data-centre rooftops, cable runs, satellite trails at zoom.
- Verify each with the buildings test and a browser screenshot.

## Then

- Translations: themed era and cult names beyond English and Japanese
  (currently English fallback in other locales).
- Desktop multiplayer: WebRTC data channels (parked), an optional relay
  with an end-to-end room key, and the desktop test suite (needs
  `pnpm install` in `apps/desktop`).
- Balance and human playtest: pacing, prices, panel density, mobile layout,
  contract tuning.
- True per-player map fog: terrain and the lineage maps are still shared;
  entity fog is done.

## Known limits (documented, not bugs)

- One world per server process; a room is a gate.
- No TLS or relay in the repo; the host operator provides reach.
- The sky layer is a stand-in derived from ground sites.
- Space-link delay is a modelled number, not a per-packet delay.
