import { describe, expect, it } from 'vitest'
import { parseJoinInput } from './room'

describe('parseJoinInput', () => {
  it('reads a full room link, a bare query and the short form', () => {
    expect(parseJoinInput('http://192.168.1.5:8000/?room=ab12cd&host=192.168.1.5:8000')).toEqual({
      code: 'AB12CD',
      host: '192.168.1.5:8000',
    })
    expect(parseJoinInput('?room=AB12CD&host=tower.local:9001')).toEqual({
      code: 'AB12CD',
      host: 'tower.local:9001',
    })
    expect(parseJoinInput('  ab12cd@tower.local:9001 ')).toEqual({
      code: 'AB12CD',
      host: 'tower.local:9001',
    })
  })

  it('rejects anything that is not a room link', () => {
    for (const bad of ['', 'hello', 'abc@host', 'ab@no-port', 'abc@host:0', 'a@host:80', 'nonsense']) {
      expect(parseJoinInput(bad), bad).toBeNull()
    }
  })
})
