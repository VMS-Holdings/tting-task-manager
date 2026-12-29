// 메일 화면의 자료: 인자가 바뀌면 지난 답을 감추기 · 먼저 보이는 변경 · 원문과 본문 그림 받기 · 칸 폭 재기.
import * as React from 'react'
import { call } from '../../api'
import type { MailDone, MailMark, MailOpened } from '../../api-types'
import { act } from '../../shell/data'
import type { Patch } from './model'

/** `key` 가 바뀐 뒤 새 답이 올 때까지 지난 답을 주지 않는다 (`useLatest` 는 지난 답을 쥐고 있다) */
export function useFresh<T>(data: T | undefined, key: string): T | undefined {
  const [last, setLast] = React.useState({ data, key })
  if (last.data === data) return last.key === key ? data : undefined
  setLast({ data, key })
  return data
}

/** 한 번에 보내는 메일 수 (서버 상한과 같다) */
const MARK_MAX = 500
/** 서버가 답한 뒤 새 목록이 올 때까지 */
const SETTLE_MS = 1500

/** 화면에 먼저 보이고 하나씩 차례로 메일 서버에 보내는 변경. 되돌리는 데 쓰는 것을 돌려준다.
 *  실패하면 그 변경만 되돌리고 `null` 을 준다. 실행 취소면 취소하는 변경을 `undoes` 로 주어 함께 걷는다 */
export function useMarks(): { patches: Patch[]; mark: (p: MailMark, undoes?: MailMark) => Promise<MailDone | null> } {
  const [patches, setPatches] = React.useState<Patch[]>([])
  const queue = React.useRef<Promise<unknown>>(Promise.resolve())
  const mark = React.useCallback((p: MailMark, undoes?: MailMark) => {
    if (!p.ids.length) return Promise.resolve({ was: [], labeled: [] })
    setPatches((list) => [...list.filter((x) => x !== undoes), p])
    const drop = () => setPatches((list) => list.filter((x) => x !== p))
    const send = async (): Promise<MailDone | null> => {
      const done: MailDone = { was: [], labeled: [] }
      for (let i = 0; i < p.ids.length; i += MARK_MAX) {
        const r = await act('mail.mark', { ...p, ids: p.ids.slice(i, i + MARK_MAX) })
        if (!r) return null
        done.was.push(...r.was)
        done.labeled.push(...r.labeled)
      }
      return done
    }
    const job = queue.current.then(send)
    queue.current = job
    void job.then((done) => (done ? setTimeout(drop, SETTLE_MS) : drop()))
    return job
  }, [])
  return { patches, mark }
}

const KEEP = 30
const opened = new Map<string, Promise<MailOpened>>()

/** 메일 서버에 있는 원문. 연 메일은 몇 통 기억한다 */
export function openMail(id: string): Promise<MailOpened> {
  const had = opened.get(id)
  if (had) return had
  const got = call('mail.open', { id })
  opened.set(id, got)
  if (opened.size > KEEP) opened.delete(opened.keys().next().value!)
  // 다른 메일 앱이 옮겼거나 연결이 끊긴 것은 다음에 다시 받아 본다
  got.then(
    (r) => r.full || opened.delete(id),
    () => opened.delete(id),
  )
  return got
}

/** `failed` 면 원문을 받지 못해 모아 둔 글만 있다 */
export function useOpened(id: string, skip: boolean): { data?: MailOpened; failed: boolean } {
  const [got, setGot] = React.useState<{ id: string; data?: MailOpened; failed: boolean }>()
  React.useEffect(() => {
    if (skip) return
    let live = true
    openMail(id).then(
      (data) => live && setGot({ id, data, failed: !data.full }),
      () => live && setGot({ id, failed: true }),
    )
    return () => {
      live = false
    }
  }, [id, skip])
  return got?.id === id ? got : { failed: false }
}

export function useWidth(): [React.RefCallback<HTMLElement>, number] {
  const [width, setWidth] = React.useState(0)
  const ref = React.useCallback((el: HTMLElement | null) => {
    if (!el) return
    const ro = new ResizeObserver(() => setWidth(el.clientWidth))
    ro.observe(el)
    setWidth(el.clientWidth)
    return () => ro.disconnect()
  }, [])
  return [ref, width]
}
