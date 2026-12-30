// 이 컴퓨터에 기억하는 이름 목록 (localStorage). 한 창에서 바꾸면 떼어 낸 창에도 보인다.
import * as React from 'react'

/** 지운 것의 이름이 끝없이 쌓이지 않게 요즘 넣은 것만 남긴다 */
export const LIST_MAX = 500

export function parseList(raw: string | null): string[] {
  try {
    const v = JSON.parse(raw ?? '[]') as unknown
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []
  } catch {
    return []
  }
}

export function withName(list: readonly string[], name: string, on: boolean): string[] {
  const rest = list.filter((x) => x !== name)
  return on ? [...rest, name].slice(-LIST_MAX) : rest
}

export interface StoredList {
  put: (name: string, on: boolean) => void
  /** 목록에 있는가. 이름이 없으면 없는 것이다 */
  useHas: (name: string | undefined) => boolean
}

export function storedList(key: string): StoredList {
  let list: readonly string[] | null = null
  const subs = new Set<() => void>()
  const read = (): readonly string[] => {
    if (list) return list
    try {
      list = parseList(localStorage.getItem(key))
    } catch {
      list = []
    }
    return list
  }
  const subscribe = (f: () => void) => {
    const other = (e: StorageEvent) => {
      if (e.key !== key && e.key !== null) return
      list = null
      f()
    }
    subs.add(f)
    window.addEventListener('storage', other)
    return () => {
      subs.delete(f)
      window.removeEventListener('storage', other)
    }
  }
  return {
    put(name, on) {
      if (read().includes(name) === on) return
      list = withName(read(), name, on)
      try {
        localStorage.setItem(key, JSON.stringify(list))
      } catch {
        /* 저장 못 해도 이번 실행에는 기억한다 */
      }
      subs.forEach((f) => f())
    },
    useHas: (name) => React.useSyncExternalStore(subscribe, () => !!name && read().includes(name)),
  }
}
