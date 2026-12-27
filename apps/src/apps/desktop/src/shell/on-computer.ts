// 화면이 읽고 쓰는 컴퓨터. `OnComputer` 아래의 `useLatest` · `useAct` · `useChatEvents` 는 같은 RPC 를 그 컴퓨터에 보낸다.
import * as React from 'react'
import { type ArgsOf, call, type Method, type ResultOf } from '../api'
import type { ChatEvent, ServerEvent } from '../api-types'

/** 비우면 이 컴퓨터 */
export const OnComputer = React.createContext<string | null>(null)
export const useOnComputer = (): string | null => React.useContext(OnComputer)

export function callOn<M extends Method>(computer: string | null, method: M, args: ArgsOf<M>): Promise<ResultOf<M>> {
  if (computer === null) return call(method, args)
  return call('remote.call', { computer, method, params: args }) as Promise<ResultOf<M>>
}

/** 이 이벤트로 바뀐 묶음. 놓친 것이 있을 수 있으면 `*`, 바뀐 것이 없으면 null */
export function changedOn(computer: string | null, e: ServerEvent): string | null {
  if (computer === null) return e.kind === 'changed' ? e.data.scope : null
  if (e.kind !== 'remote_event' || e.data.computer !== computer) return null
  if (e.data.type === 'open') return '*'
  return e.data.type === 'changed' && typeof e.data.data?.scope === 'string' ? e.data.data.scope : null
}

export function chatOn(computer: string | null, e: ServerEvent): ChatEvent | null {
  if (computer === null) return e.kind === 'chat' ? e.data : null
  if (e.kind !== 'remote_event' || e.data.computer !== computer || !e.data.session) return null
  if (e.data.type === 'open' || e.data.type === 'changed') return null
  return { ...e.data.data, type: e.data.type, sessionId: e.data.session } as ChatEvent
}

interface Paced {
  (): void
  cancel(): void
}

/** `delay` 뒤에 한 번 부르고, 이어서 또 오면 `gap` 마다 한 번만 부른다. 이벤트가 끊이지 않아도 미루기만 하지 않는다 */
export function paced(fn: () => void, delay: number, gap: number): Paced {
  let timer: ReturnType<typeof setTimeout> | null = null
  let last = -Infinity
  const p = (() => {
    timer ??= setTimeout(
      () => {
        timer = null
        last = Date.now()
        fn()
      },
      Math.max(delay, last + gap - Date.now()),
    )
  }) as Paced
  p.cancel = () => {
    if (timer) clearTimeout(timer)
    timer = null
  }
  return p
}

/** 창이 보이는 동안 `ms` 마다 부른다. 다시 보이면 바로 부른다 */
export function usePulse(fn: () => void, ms: number, active: boolean): void {
  const ref = React.useRef(fn)
  React.useLayoutEffect(() => {
    ref.current = fn
  })
  React.useEffect(() => {
    if (!active) return
    const beat = () => document.visibilityState === 'visible' && ref.current()
    beat()
    const h = setInterval(beat, ms)
    document.addEventListener('visibilitychange', beat)
    return () => {
      clearInterval(h)
      document.removeEventListener('visibilitychange', beat)
    }
  }, [ms, active])
}
