# Brand: The Human Network Box

## Idea

**A living network inside a box.** The mark is one image that says the
whole game: a box (the world, the map, the machine) holding a small
network whose centre is a warm gold node - a person. Around it, cyan
nodes and blue links. It reads as a circuit, a constellation and a
community at the same time, and it survives being 16 pixels wide.

The name is long on purpose. "The Human Network Box" carries the three
words the game is about: people, networks, and the contained sandbox
world. The short form is **NetworkBox** (icon, splash, tight UI).

## Palette

| Role | Colour |
|---|---|
| Night (background) | `#0d1424` |
| Box frame | `#24354d` |
| Box highlight | `#33507a` |
| Link | `#2b6a9c` |
| Deep link | `#1f4a6e` |
| Network node | `#7fd4ff` |
| Community node | `#6ff0d0` |
| Human node | `#ffd166` |

Warm gold is reserved for the human and for money/attention. Cyan is
infrastructure. The background is night, because a network is most
beautiful lit.

## Assets

All of them come from one 16×16 grid in `scripts/lib/mark.mjs`:

- **Favicon / app icons**: `favicon.svg`, `favicon.ico`, `favicon-16x16.png`,
  `favicon-32x32.png`, `apple-touch-icon.png`, `android-chrome-192x192.png`,
  `android-chrome-512x512.png` in `apps/web/public/`.
- **Desktop icons**: `apps/desktop/build/icon.png` (1024), `icon.ico`, `icon.icns`.
- **Header / in-app**: `apps/web/src/ui/brand/LogoMark.tsx`, fed by the
  generated `mark.ts`.
- **Splash**: the mark image above the title in `apps/web/index.html`.
- **Social cover**: `apps/web/public/og-cover.png` (1200×630), drawn by
  `scripts/brand-cover.mjs` with the same mark and the live OG card's 5×7 font.
- **Live OG card**: `apps/server/src/og_image.rs` draws the mark, the
  wordmark and the tagline over the current world snapshot.

Regenerate after editing the mark or the palette:

```bash
node scripts/brand-icons.mjs   # favicon, app icons, desktop icons, mark.ts
node scripts/brand-cover.mjs   # the static social cover
```

## Rules

- Never scale the mark with smoothing: it is pixel art (`crispEdges`,
  nearest-neighbour) at every size.
- Keep at least one mark-cell of empty space around it on a busy surface.
- On light surfaces, put the mark on its own night tile rather than
  recolouring it.
- The long name is written "The Human Network Box"; the short one
  "NetworkBox" with no space.
