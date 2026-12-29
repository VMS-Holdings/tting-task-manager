import { describe, expect, it } from 'vitest'
import { parsePop, popHash } from './pop'

describe('떼어 낸 창의 주소', () => {
  it('할 일 · Run · 결과물 · workspace 를 그대로 싣고 읽는다', () => {
    for (const p of [{ task: '#T1001', run: 'R4001', ws: 'acme & co' }, { task: '#T1', out: 'PV4' }]) expect(parsePop(popHash(p))).toEqual(p)
  })
  it('보여 줄 것이 없는 주소와 다른 화면의 주소는 읽지 않는다', () => {
    for (const h of ['', '#/desk', '#/pop', '#/pop?task=%23T1', '#/pop?run=R1', '#/rooms?task=%23T1&run=R1']) expect(parsePop(h)).toBeNull()
  })
})
