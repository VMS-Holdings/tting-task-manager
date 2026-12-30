// 자료 불러오기 훅. 화면이 숨으면 멈추고, 다시 보이거나 `changed` 이벤트가 오면 새로 부른다.
import * as React from 'react'
import { call, CallError, errorText, onServerEvent, WS_METHODS, type ArgsOf, type Method, type ResultOf } from '../api'
import type { ServerEvent } from '../api-types'
import { t, useLang } from '../i18n'
import { toast } from '@tting-task-manager/ui'
import { callOn, changedOn, paced, useOnComputer } from './on-computer'
import { useWorkspace } from './workspace'

const OFFLINE_RETRY_MS = 2000
/** 다른 컴퓨터의 자료를 이벤트마다 다시 읽는 간격. 명령은 계정마다 1분 120번이고 폰 · 웹과 나눠 쓴다 */
const AWAY_DELAY_MS = 300
const AWAY_GAP_MS = 4000

export interface Latest<T> {
  data: T | undefined
  error: string | null
  loading: boolean
  reload: () => void
  set: React.Dispatch<React.SetStateAction<T | undefined>>
}

export function useLatest<M extends Method>(
  method: M,
  args: ArgsOf<M>,
  opts: { active?: boolean; scopes?: string[]; skip?: boolean; pollMs?: number; /** 다른 컴퓨터일 때 다시 읽는 간격 */ awayGapMs?: number; /** 앱 밖에서도 바뀌는 자료: 화면이나 창으로 돌아오면 다시 읽는다 */ outside?: boolean; /** 인자가 바뀌면 새 답이 올 때까지 앞 인자의 자료를 보이지 않는다 */ exact?: boolean } = {},
): Latest<ResultOf<M>> {
  const { active = true, scopes = [], skip = false, pollMs, awayGapMs = AWAY_GAP_MS, outside = false, exact = false } = opts
  const computer = useOnComputer()
  const [data, setData] = React.useState<ResultOf<M>>()
  const [dataKey, setDataKey] = React.useState<string>()
  const [error, setError] = React.useState<string | null>(null)
  const [loading, setLoading] = React.useState(!skip)
  const [offline, setOffline] = React.useState(false)
  const workspace = useWorkspace()
  // 서버는 이름 · 문구를 요청 언어로 적어 준다. 언어가 바뀌면 다시 부른다
  const lang = useLang()
  // workspace 를 받는 RPC 는 workspace 가 바뀌면 다시 부른다
  const key = JSON.stringify(computer === null && WS_METHODS.has(method) ? { workspace: workspace ?? undefined, ...args } : args)
  const stale = React.useRef(true)
  const seq = React.useRef(0)

  const load = React.useCallback(() => {
    if (skip) return
    const my = ++seq.current
    setLoading(true)
    callOn(computer, method, JSON.parse(key) as ArgsOf<M>)
      .then((v) => {
        if (my !== seq.current) return
        setData(v)
        setDataKey(key)
        setError(null)
        setOffline(false)
        stale.current = false
      })
      .catch((e: unknown) => {
        if (my !== seq.current) return
        setError(errorText(e))
        setOffline(e instanceof CallError && e.code === 'unavailable')
      })
      .finally(() => {
        if (my === seq.current) setLoading(false)
      })
  }, [computer, method, key, skip, lang])

  React.useEffect(() => {
    stale.current = true
  }, [computer, key, lang])

  React.useEffect(() => {
    if (active && stale.current) load()
  }, [active, load])

  const scopeKey = scopes.join(',')
  React.useEffect(() => {
    if (!scopeKey) return
    const want = scopeKey.split(',')
    const again = computer === null ? null : paced(load, AWAY_DELAY_MS, awayGapMs)
    const off = onServerEvent((e) => {
      const scope = changedOn(computer, e)
      if (scope === null || (scope !== '*' && !want.includes(scope))) return
      stale.current = true
      if (active) (again ?? load)()
    })
    return () => {
      off()
      again?.cancel()
    }
  }, [scopeKey, active, load, computer, awayGapMs])

  React.useEffect(() => {
    if (!pollMs || !active) return
    const h = setInterval(load, pollMs)
    return () => clearInterval(h)
  }, [pollMs, active, load])

  React.useEffect(() => {
    if (!outside) return
    if (!active) {
      stale.current = true
      return
    }
    window.addEventListener('focus', load)
    return () => window.removeEventListener('focus', load)
  }, [outside, active, load])

  // 첫 실행처럼 서버가 아직 안 떴을 때 실패한 화면은 서버가 뜨면 스스로 다시 부른다
  React.useEffect(() => {
    if (!offline || !active) return
    const h = setInterval(load, OFFLINE_RETRY_MS)
    return () => clearInterval(h)
  }, [offline, active, load])

  return { data: exact && dataKey !== key ? undefined : data, error, loading, reload: load, set: setData }
}

/** 동작 RPC(또는 셸 명령 같은 다른 약속): 실패하면 토스트, 성공 값을 돌려준다 */
export function act<M extends Method>(method: M, args: ArgsOf<M>): Promise<ResultOf<M> | undefined>
export function act<R>(job: Promise<R>): Promise<R | undefined>
export async function act(target: Method | Promise<unknown>, args?: unknown): Promise<unknown> {
  try {
    return await (typeof target === 'string' ? call(target, args as never) : target)
  } catch (e) {
    toast(t('common.error', { message: errorText(e) }), { level: 'error' })
    return undefined
  }
}

/** `act` 와 같고, `OnComputer` 아래에서는 그 컴퓨터에 보낸다 */
export function useAct(): <M extends Method>(method: M, args: ArgsOf<M>) => Promise<ResultOf<M> | undefined> {
  const computer = useOnComputer()
  return React.useCallback((method, args) => act(callOn(computer, method, args)), [computer])
}

/** 서버 이벤트 구독. 처리기는 늘 최신 것을 부른다 */
export function useServerEvent(handler: (e: ServerEvent) => void): void {
  const ref = React.useRef(handler)
  React.useLayoutEffect(() => {
    ref.current = handler
  })
  React.useEffect(() => onServerEvent((e) => ref.current(e)), [])
}
