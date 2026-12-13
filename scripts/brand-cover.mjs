// Draws the static social cover (apps/web/public/og-cover.png) from the
// same pixel mark and the same 5×7 font the live OG card uses. Run with
//   node scripts/brand-cover.mjs
// after editing the mark in brand-icons.mjs or the colours here.

import { writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
import { encodePng } from './lib/png.mjs'
import { MARK, COLORS } from './lib/mark.mjs'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const W = 1200
const H = 630

const BG = [11, 17, 32]
const DOT = [19, 28, 46]
const LINK = [23, 49, 74]
const NODE = [43, 106, 156]
const NODE_HOT = [127, 212, 255]
const NODE_GOLD = [255, 209, 102]
const WHITE = [238, 244, 248]
const CYAN = [127, 212, 255]
const GOLD = [255, 209, 102]
const DIM = [140, 160, 190]
const DIM2 = [92, 111, 140]

const rgba = Buffer.alloc(W * H * 4)
function set(x, y, c) {
  if (x < 0 || y < 0 || x >= W || y >= H) return
  const i = (y * W + x) * 4
  rgba[i] = c[0]
  rgba[i + 1] = c[1]
  rgba[i + 2] = c[2]
  rgba[i + 3] = 255
}
function fill(c) {
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) set(x, y, c)
}
function rect(x, y, w, h, c) {
  for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) set(x + i, y + j, c)
}
function line(x0, y0, x1, y1, c) {
  let dx = Math.abs(x1 - x0)
  let dy = -Math.abs(y1 - y0)
  const sx = x0 < x1 ? 1 : -1
  const sy = y0 < y1 ? 1 : -1
  let err = dx + dy
  for (;;) {
    set(x0, y0, c)
    if (x0 === x1 && y0 === y1) break
    const e2 = 2 * err
    if (e2 >= dy) {
      err += dy
      x0 += sx
    }
    if (e2 <= dx) {
      err += dx
      y0 += sy
    }
  }
}

const GLYPHS = {
  A: [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
  B: [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
  C: [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
  D: [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
  E: [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
  F: [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
  G: [0b01110, 0b10001, 0b10000, 0b10011, 0b10001, 0b10001, 0b01110],
  H: [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
  I: [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
  J: [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
  K: [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
  L: [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
  M: [0b10001, 0b11011, 0b10101, 0b10001, 0b10001, 0b10001, 0b10001],
  N: [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
  O: [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
  P: [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
  Q: [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
  R: [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
  S: [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
  T: [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
  U: [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
  V: [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
  W: [0b10001, 0b10001, 0b10001, 0b10001, 0b10101, 0b11011, 0b10001],
  X: [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
  Y: [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
  Z: [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
  ' ': [0, 0, 0, 0, 0, 0, 0],
  '-': [0, 0, 0, 0b01110, 0, 0, 0],
}

function text(str, x, y, scale, color) {
  let cx = x
  for (const ch of str) {
    const rows = GLYPHS[ch] ?? GLYPHS[' ']
    rows.forEach((row, ry) => {
      for (let col = 0; col < 5; col++) {
        if ((row >> (4 - col)) & 1) rect(cx + col * scale, y + ry * scale, scale, scale, color)
      }
    })
    cx += 6 * scale
  }
}

function mark(x, y, scale) {
  MARK.forEach((row, ry) => {
    ;[...row].forEach((ch, cx) => {
      const c = COLORS[ch]
      if (!c) return
      const n = Number.parseInt(c.slice(1), 16)
      rect(x + cx * scale, y + ry * scale, scale, scale, [(n >> 16) & 255, (n >> 8) & 255, n & 255])
    })
  })
}

// Background: deep navy with a quiet dot grid.
fill(BG)
for (let y = 8; y < H; y += 24) for (let x = 8; x < W; x += 24) set(x, y, DOT)

// A faint constellation behind the text, so the card reads as a network.
const nodes = [
  [760, 90],
  [980, 150],
  [860, 300],
  [1080, 330],
  [700, 430],
  [940, 500],
  [1120, 520],
  [620, 250],
  [1040, 220],
]
for (let i = 0; i < nodes.length; i++)
  for (let j = i + 1; j < nodes.length; j++) {
    const [ax, ay] = nodes[i]
    const [bx, by] = nodes[j]
    if (Math.hypot(ax - bx, ay - by) < 260) line(ax, ay, bx, by, LINK)
  }
nodes.forEach(([x, y], i) => {
  const c = i === 2 ? NODE_GOLD : i === 5 ? NODE_HOT : NODE
  rect(x - 2, y - 2, 5, 5, c)
})

// The mark, then the wordmark.
mark(72, 150, 18)
text('THE HUMAN', 410, 132, 9, WHITE)
text('NETWORK', 410, 224, 9, CYAN)
text('BOX', 410, 316, 9, GOLD)
rect(410, 410, 120, 4, GOLD)
text('A NETWORK CIVILISATION SANDBOX', 410, 440, 2, DIM)
text('PLAY SOLO OR WITH FRIENDS', 410, 478, 2, DIM2)

writeFileSync(path.join(ROOT, 'apps/web/public/og-cover.png'), encodePng(W, H, rgba))
console.log('og-cover.png written', W, 'x', H)
