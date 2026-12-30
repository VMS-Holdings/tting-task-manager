// 칸(플러그인 · HTML 결과물) 안에서 누른 셸 단축키와 AI 비서를 부르는 키를 셸이 받게 한다 (b02 §6-2 `key` · `hold`). 칸 문서에 넣는 스크립트는 데스크톱(page_scheme.rs)도 같은 파일을 읽는다.
import * as React from 'react'
import { isShellKey } from '../screens/plugins/model'
import { holdFromFrame } from '../shell/hold'
import source from './send-keys.js?raw'

const TAG = `<script>${source.trim()}</script>`
/** srcdoc 은 앱 화면의 CSP 를 물려받아 tauri.conf.json 의 script-src 에도 같은 값이 있어야 한다 */
export const KEYS_HASH = 'sha256-gWNqzDuVivMrhtsb0E7BjXcEqsdJyDabnH26k1UcIls='

const putFirst = (html: string, tag: string) => html.replace(/^(\s*<!doctype[^>]*>)?/i, (doctype) => doctype + tag)

export const withKeys = (html: string): string => putFirst(html, TAG)

/** 문서의 스크립트는 막고 키를 넘기는 것만 돌린다. WebKit 은 스크립트를 끈 iframe 에서 부모가 단 리스너도 부르지 않는다 */
export const withKeysOnly = (html: string): string => putFirst(html, `<meta http-equiv="Content-Security-Policy" content="script-src '${KEYS_HASH}'">${TAG}`)

export function pressInShell(m: Record<string, unknown>): void {
  if (!isShellKey(m)) return
  window.dispatchEvent(
    new KeyboardEvent('keydown', { key: String(m.key), code: String(m.code ?? ''), metaKey: !!m.metaKey, ctrlKey: !!m.ctrlKey, shiftKey: !!m.shiftKey, altKey: !!m.altKey }),
  )
}

/** 믿을 수 없는 문서라 초점이 그 칸에 있을 때, 수정 키가 붙은 것과 AI 비서를 부르는 키만 받는다 */
export function useFrameKeys(frame: React.RefObject<HTMLIFrameElement | null>): void {
  React.useEffect(() => {
    const onMessage = (e: MessageEvent) => {
      const el = frame.current
      const m = (e.data ?? {}) as Record<string, unknown>
      if (!el || e.source !== el.contentWindow || document.activeElement !== el) return
      if (m.kind === 'key' && (m.metaKey || m.ctrlKey)) pressInShell(m)
      else if (m.kind === 'hold') holdFromFrame(m.on, m.key)
    }
    window.addEventListener('message', onMessage)
    return () => window.removeEventListener('message', onMessage)
  }, [frame])
}
