// 같은 계정으로 로그인한 내 다른 컴퓨터. 사이드바 · 새 할 일 입력 · 「내 컴퓨터」 화면이 같이 읽는다.
import * as React from 'react'
import type { Computer } from '../api-types'
import { call, errorText, onServerEvent } from '../api'

/** 이 안에 읽은 목록은 다시 읽지 않는다 */
const FRESH_MS = 60_000

interface State {
  items: Computer[]
  error: string | null
  loaded: boolean
}
let state: State = { items: [], error: null, loaded: false }
let readAt = -Infinity
let wired = false
const subs = new Set<() => void>()

export function readComputers(force = false): void {
  if (!force && Date.now() - readAt < FRESH_MS) return
  readAt = Date.now()
  const set = (next: State) => {
    state = next
    subs.forEach((f) => f())
  }
  call('remote.computers', {}).then(
    ({ items }) => set({ items, error: null, loaded: true }),
    (e: unknown) => set({ ...state, error: errorText(e), loaded: true }),
  )
}

function subscribe(f: () => void): () => void {
  subs.add(f)
  if (!wired) {
    wired = true
    onServerEvent((e) => {
      if (e.kind === 'changed' && e.data.scope === 'tting') readComputers(true)
    })
    window.addEventListener('focus', () => readComputers())
    readComputers()
  }
  return () => {
    subs.delete(f)
  }
}

export const useComputers = (): State => React.useSyncExternalStore(subscribe, () => state)

const PLATFORMS: Record<string, string> = { macos: 'macOS', darwin: 'macOS', windows: 'Windows', linux: 'Linux' }
export const platformName = (p: string | null): string | null => (p ? (PLATFORMS[p.toLowerCase()] ?? p) : null)
export const computerName = (c: Computer): string => c.name ?? platformName(c.platform) ?? c.id.slice(0, 8)
