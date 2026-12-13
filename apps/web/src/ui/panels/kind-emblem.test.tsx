import { renderToStaticMarkup } from 'react-dom/server'
import { describe, expect, it } from 'vitest'
import { KindEmblem } from './kind-emblem'

const KINDS = ['isp', 'vendor', 'white_hat', 'black_hat', 'community_mesh', 'regulator']

describe('KindEmblem', () => {
  it('draws a different emblem for every company kind', () => {
    const drawn = new Set(KINDS.map((kind) => renderToStaticMarkup(<KindEmblem kind={kind} />)))
    expect(drawn.size).toBe(KINDS.length)
    for (const html of drawn) expect(html).toContain('<rect')
  })

  it('draws nothing for a kind it does not know', () => {
    expect(renderToStaticMarkup(<KindEmblem kind="nope" />)).toBe('')
  })
})
