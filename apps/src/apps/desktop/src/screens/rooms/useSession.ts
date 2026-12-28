// 대화 하나의 메시지 + 실시간 흐름 (ChatEvent)
import * as React from 'react'
import type { Approval, Message, Session } from '../../api-types'
import { useChatEvents } from '../../parts/live-chat'
import { useAct, useLatest, useServerEvent } from '../../shell/data'
import { debounce } from '../../shell/debounce'
import { type RoomTarget, useRoomTarget } from '../../shell/float'
import { changedOn, paced, useOnComputer } from '../../shell/on-computer'
import { flowCut, flowMore, flowOver, flowShown, flowWritten, NO_FLOW } from './answer-flow'
import { keepEarlier, linesToAsk } from './keep-earlier'

/** 이벤트가 몰릴 때 메시지를 한 번만 다시 읽도록 기다리는 시간 */
const RELOAD_DELAY_MS = 120
const AWAY_RELOAD_DELAY_MS = 200
const AWAY_RELOAD_GAP_MS = 2000
/** 다른 컴퓨터가 한 번에 주는 가장 많은 줄 수 */
const AWAY_PAGE = 50
const NONE: number[] = []

export interface SessionView {
  messages: Message[]
  /** 아직 끝나지 않은 대답 글 */
  live: string
  busy: boolean
  /** 이번 턴 오류 (error 이벤트) */
  failure: string | null
  /** 다시 열었을 때도 아는, 서버가 본 실행 중 */
  running: boolean
  /** 지금 답을 시작한 때. 답하는 중이 아니거나 모르면 null */
  since: number | null
  /** 앞 답이 끝나기를 기다리는 말의 순번 */
  queued: number[]
  approvals: Approval[]
  /** 대화의 모델 · 턴 수 */
  session: Session | undefined
  setBusy: (b: boolean) => void
  loading: boolean
  error: string | null
  reload: () => void
  /** 앞의 기록을 더 읽는다 (다른 컴퓨터의 대화에 더 있을 때만) */
  older?: () => Promise<void>
}

export function useSession(session: string | null | undefined, active: boolean): SessionView {
  const computer = useOnComputer()
  const send = useAct()
  const kept = React.useRef<Message[]>([])
  const limit = computer === null && kept.current[0]?.session_id === session ? linesToAsk(kept.current) : undefined
  const q = useLatest('chat.messages', { session: session ?? '', limit }, { active, skip: !session })
  const messages = React.useMemo(() => (kept.current = keepEarlier(kept.current, q.data?.items ?? [])), [q.data])
  const room = useLatest('chat.room', { session: session ?? '' }, { active, skip: !session, scopes: ['chat'] })
  const [flow, setFlow] = React.useState(NO_FLOW)
  const records = React.useRef(q.data)
  records.current = q.data
  const [began, setBegan] = React.useState<number | null>(null)
  const busy = began !== null
  const setBusy = React.useCallback((on: boolean) => setBegan((at) => (on ? (at ?? Date.now()) : null)), [])
  const [failure, setFailure] = React.useState<string | null>(null)
  const reloadRef = React.useRef(q.reload)
  reloadRef.current = q.reload
  const soon = React.useMemo(() => {
    const again = () => reloadRef.current()
    return computer === null ? debounce(again, RELOAD_DELAY_MS) : paced(again, AWAY_RELOAD_DELAY_MS, AWAY_RELOAD_GAP_MS)
  }, [computer])
  const [front, setFront] = React.useState<string | null>(null)

  React.useEffect(() => {
    setFlow(NO_FLOW)
    setBusy(false)
    setFailure(null)
    return () => soon.cancel()
  }, [session, soon, setBusy])

  useChatEvents(session, (c) => {
    if (c.type === 'closed' || c.type === 'error' || (c.type === 'done' && !c.continues)) room.set((r) => r && { ...r, busy: false, turn: null })
    if (c.type === 'approval' || c.type === 'approval_answered' || c.type === 'done' || c.type === 'closed' || c.type === 'error') room.reload()
    if (c.type === 'error') setFailure(c.message)
    if (c.type === 'turn' || c.type === 'tool') setFailure(null)
    if (c.type === 'text') {
      setBusy(true)
      const last = kept.current.at(-1)?.seq ?? -1
      setFlow((f) => flowMore(f, c.text, last))
    } else if (c.type === 'done') {
      setBusy(false)
      const had = records.current
      setFlow((f) => flowOver(f, had))
      // 끝난 답이 든 기록을 바로 읽는다. 앞서 보낸 읽기의 답은 버려져, 다음에 오는 기록에는 이 답이 들어 있다
      soon.cancel()
      reloadRef.current()
    } else if (c.type === 'error' || c.type === 'closed') {
      setBusy(false)
      setFlow(NO_FLOW)
      soon()
    } else {
      if (c.type === 'tool') setBusy(true)
      // 도구를 쓰기 전의 글은 서버가 기록에 남겼다. 다음 읽기에 보이면 흘러나온 글에서 뺀다
      if (c.type === 'tool' && c.parent === null) setFlow(flowCut)
      soon()
    }
  })

  useServerEvent((e) => {
    if (changedOn(computer, e) === '*') soon()
  })

  const first = messages[0]
  const older = async () => {
    if (!first) return
    const r = await send('chat.messages', { session: first.session_id, before_seq: first.seq, limit: AWAY_PAGE })
    if (!r || kept.current[0]?.session_id !== first.session_id) return
    if (!r.items.length) return setFront(first.session_id)
    q.set({ items: [...r.items, ...kept.current] })
  }
  const more = computer !== null && !!first && first.seq > 1 && first.session_id === session && front !== session

  const own = room.data?.id === session ? room.data : undefined
  const live = React.useMemo(() => flowShown(flow, q.data, flowWritten(flow, messages)), [flow, q.data, messages])
  const turn = own?.turn
  const since = turn ? Date.parse(turn.since) : began
  return { messages, live, busy, running: !!own?.busy || !!turn, since, queued: turn?.queued ?? NONE, approvals: own?.approvals ?? [], session: own, failure, setBusy, loading: q.loading && !q.data, error: q.error, reload: q.reload, older: more ? older : undefined }
}

/** 이 대화를 떠 있는 입력의 「보낼 곳」으로 알린다 (일반 대화). 대화 탭 작업대는 칸 아래 입력(RoomComposer)을 쓴다 */
export function useChatTarget(
  view: SessionView,
  to: (Omit<RoomTarget, 'busy' | 'send'> & { send: (text: string, files: string[]) => Promise<unknown> }) | null,
): void {
  const send = async (text: string, files: string[]) => {
    view.setBusy(true)
    const r = await to?.send(text, files)
    if (r === undefined) view.setBusy(false)
    view.reload()
    return r !== undefined
  }
  useRoomTarget(to && { ...to, busy: view.busy || view.running, send })
}
