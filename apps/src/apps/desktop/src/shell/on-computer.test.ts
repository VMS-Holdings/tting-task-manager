import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ServerEvent } from '../api-types'
import { changedOn, chatOn, paced } from './on-computer'

const away = (computer: string, type: string, session: string | null, data: object): ServerEvent =>
  ({ kind: 'remote_event', data: { computer, id: '1', type, session, data, at: '2026-12-27T00:00:00Z' } }) as ServerEvent
const here = { kind: 'changed', data: { scope: 'items' } } as ServerEvent

describe('어느 컴퓨터의 이벤트인가', () => {
  it('이 컴퓨터 화면은 다른 컴퓨터의 이벤트에 움직이지 않는다', () => {
    expect(changedOn(null, here)).toBe('items')
    expect(changedOn(null, away('A', 'changed', null, { scope: 'items' }))).toBeNull()
    expect(chatOn(null, away('A', 'done', 'S1', {}))).toBeNull()
  })
  it('다른 컴퓨터 화면은 그 컴퓨터의 이벤트만 듣는다', () => {
    expect(changedOn('A', here)).toBeNull()
    expect(changedOn('A', away('B', 'changed', null, { scope: 'items' }))).toBeNull()
    expect(changedOn('A', away('A', 'changed', null, { scope: 'items' }))).toBe('items')
  })
  it('이어진 순간에는 놓친 것이 있을 수 있어 모두 다시 읽는다', () => {
    expect(changedOn('A', away('A', 'open', null, {}))).toBe('*')
  })
  it('대화 이벤트는 이 컴퓨터의 대화 이벤트와 같은 모양이 된다', () => {
    expect(chatOn('A', away('A', 'delta', 'S1', { text: 'x' }))).toEqual({ type: 'delta', sessionId: 'S1', text: 'x' })
    expect(chatOn('A', away('A', 'changed', 'S1', { scope: 'chat' }))).toBeNull()
    expect(chatOn('A', away('B', 'delta', 'S1', { text: 'x' }))).toBeNull()
  })
})

describe('paced', () => {
  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())

  it('이벤트가 끊이지 않아도 간격마다 한 번씩은 부르고, 그보다 자주 부르지 않는다', () => {
    const fn = vi.fn()
    const p = paced(fn, 300, 4000)
    for (let i = 0; i < 120; i++) {
      p()
      vi.advanceTimersByTime(100)
    }
    expect(fn).toHaveBeenCalledTimes(3)
    vi.advanceTimersByTime(4000)
    expect(fn).toHaveBeenCalledTimes(4)
  })
  it('취소하면 남은 것을 부르지 않는다', () => {
    const fn = vi.fn()
    const p = paced(fn, 300, 4000)
    p()
    p.cancel()
    vi.advanceTimersByTime(10_000)
    expect(fn).not.toHaveBeenCalled()
  })
})
