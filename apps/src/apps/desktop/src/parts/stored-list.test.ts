// @vitest-environment jsdom
import * as React from 'react'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { describe, expect, it } from 'vitest'
import { LIST_MAX, parseList, storedList, withName } from './stored-list'

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

describe('이름 목록', () => {
  it('못 읽는 값은 빈 목록이다', () => {
    for (const raw of [null, '', '{', 'null', '3', '{"a":1}', '"#T1"']) expect(parseList(raw)).toEqual([])
    expect(parseList('["#T1", 2, null, "#T2"]')).toEqual(['#T1', '#T2'])
  })

  it('무작위로 넣고 빼도: 마지막에 한 대로 남고, 두 번 해도 같고, 저장했다 읽어도 같고, 끝없이 늘지 않는다', () => {
    let seed = 7
    const rand = (n: number) => (seed = (seed * 48271) % 2147483647) % n
    let list: string[] = []
    const want = new Map<string, boolean>()
    for (let i = 0; i < 2000; i++) {
      const [name, on] = [`#T${rand(40)}`, rand(2) === 1]
      list = withName(list, name, on)
      want.set(name, on)
      expect(withName(list, name, on)).toEqual(list)
      expect(parseList(JSON.stringify(list))).toEqual(list)
      expect(new Set(list).size).toBe(list.length)
      for (const [t, has] of want) expect(list.includes(t)).toBe(has)
    }
    for (let i = 0; i < LIST_MAX + 20; i++) list = withName(list, `#N${i}`, true)
    expect(list).toHaveLength(LIST_MAX)
    expect(list.at(-1)).toBe(`#N${LIST_MAX + 19}`)
  })
})

it('다른 창에서 바꾼 것이 보이고, 그 뒤에 이 창에서 넣어도 지워지지 않는다', async () => {
  const names = storedList('test.names')
  const host = document.body.appendChild(document.createElement('div'))
  const root = createRoot(host)
  const Probe = () => React.createElement('p', null, ['a', 'b', undefined].map((n) => (names.useHas(n) ? '1' : '0')).join(''))
  await act(async () => root.render(React.createElement(Probe)))
  expect(host.textContent).toBe('000')

  localStorage.setItem('test.names', '["b"]')
  await act(async () => window.dispatchEvent(new StorageEvent('storage', { key: 'other.names' })))
  expect(host.textContent).toBe('000')
  await act(async () => window.dispatchEvent(new StorageEvent('storage', { key: 'test.names' })))
  expect(host.textContent).toBe('010')

  await act(async () => names.put('a', true))
  expect(host.textContent).toBe('110')
  expect(localStorage.getItem('test.names')).toBe('["b","a"]')
  await act(async () => root.unmount())
  host.remove()
})
