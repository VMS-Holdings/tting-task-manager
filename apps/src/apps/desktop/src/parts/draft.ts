// 보내지 않은 글. 방 · Run 을 옮겨 다녀 칸이 다시 그려져도 앱이 켜져 있는 동안 남는다.
import * as React from 'react'

const drafts = new Map<string, string>()
const redraws = new Set<() => void>()
const watchers = new Set<(key: string, text: string) => void>()

export const peekDraft = (key: string): string => drafts.get(key) ?? ''

function store(key: string, text: string): void {
  if (text) drafts.set(key, text)
  else drafts.delete(key)
  redraws.forEach((f) => f())
}

/** 밖에서 채운다: 아직 열지 않은 방의 입력, 다른 창에서 쓴 글 */
export const fillDraft = store

function put(key: string, text: string): void {
  store(key, text)
  watchers.forEach((f) => f(key, text))
}

/** 이 창에서 쓴 글을 본다 (`fillDraft` 로 채운 것은 빼고) */
export function onDraft(f: (key: string, text: string) => void): () => void {
  watchers.add(f)
  return () => void watchers.delete(f)
}

export function useDraft(key: string): [string, (text: string) => void] {
  const [[text = '']] = useDrafts([key])
  return [text, React.useCallback((next: string) => put(key, next), [key])]
}

/** 여러 칸의 글을 한곳에서 읽고 쓴다 */
export function useDrafts(keys: readonly string[]): [string[], (key: string, text: string) => void] {
  const [, redraw] = React.useReducer((n: number) => n + 1, 0)
  React.useEffect(() => {
    redraws.add(redraw)
    return () => void redraws.delete(redraw)
  }, [])
  return [keys.map(peekDraft), put]
}
