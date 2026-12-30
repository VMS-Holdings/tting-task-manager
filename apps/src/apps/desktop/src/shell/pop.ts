// 할 일 방에서 떼어 낸 창 (#/pop): 여는 길, 주소, 앱 창과 주고받는 말. 브라우저(고정 자료 · 시험)에서는 팝업 창과 BroadcastChannel 로 한다.
import { inTauri, onShellEvent, shell } from '../api'
import { fillDraft, onDraft, peekDraft } from '../parts/draft'
import { postPort } from '../parts/post-message'
import { debounce } from './debounce'
import { deskOpenApp } from './desk'
import { peekWorkspace } from './workspace'

export interface PopTarget {
  task: string
  run?: string
  out?: string
  ws?: string
}

const KEYS = ['task', 'run', 'out', 'ws'] as const

export function popHash(p: PopTarget): string {
  const q = new URLSearchParams()
  for (const k of KEYS) if (p[k]) q.set(k, p[k])
  return `#/pop?${q.toString()}`
}

export function parsePop(hash: string): PopTarget | null {
  if (!hash.startsWith('#/pop?')) return null
  const q = new URLSearchParams(hash.slice('#/pop?'.length))
  const p = Object.fromEntries(KEYS.flatMap((k) => (q.get(k) ? [[k, q.get(k)!]] : []))) as unknown as PopTarget
  return p.task && (p.run || p.out) ? p : null
}

const popId = (p: PopTarget): string => (p.run ? `run:${p.run}` : `out:${p.out}`)

/** `dropped`: 끌어다 놓은 자리에 연다. 열지 못하면 던진다 */
export async function openPop(p: PopTarget, title: string, dropped: boolean): Promise<void> {
  const id = popId(p)
  const hash = popHash({ ...p, ws: peekWorkspace() ?? undefined })
  if (inTauri) await shell('pop_open', { id, hash, title, dropped })
  else if (!window.open(`${location.pathname}${location.search}${hash}`, id, 'popup,width=760,height=820')) throw new Error('popup blocked')
}

/** 떼어 낸 창 `id` 를 끌어 앱 창 위에 있다 (데스크톱이 알린다). `at` 은 앱 창 안의 자리(0..1), 벗어나면 null */
export interface PopOver {
  id: string
  at: [x: number, y: number] | null
  dropped: boolean
}

type Peer = { draft: string; text: string } | { ask: string } | { route: unknown } | { over: PopOver } | { back: string }
type Sent = Peer & { from: string }

const PEER = 'tting-task-manager://peer'
const me = crypto.randomUUID()
const channel = !inTauri && typeof BroadcastChannel !== 'undefined' ? new BroadcastChannel(PEER) : null

function tell(m: Peer): void {
  const sent: Sent = { ...m, from: me }
  if (inTauri) void import('@tauri-apps/api/event').then(({ emit }) => emit(PEER, sent))
  else if (channel) postPort(channel, sent)
}

/** 듣기 시작한 뒤에 끝난다. 답은 그만 듣기다 */
async function hear(cb: (m: Peer) => void): Promise<() => void> {
  const on = (m: Sent) => m.from !== me && cb(m)
  if (inTauri) return onShellEvent<Sent>(PEER, on)
  const heard = (e: MessageEvent<Sent>) => on(e.data)
  channel?.addEventListener('message', heard)
  return () => channel?.removeEventListener('message', heard)
}

function hearWhile(cb: (m: Peer) => void): () => void {
  let off: (() => void) | null = null
  let gone = false
  void hear(cb).then((f) => (gone ? f() : (off = f)))
  return () => {
    gone = true
    off?.()
  }
}

/** 떼어 낸 창을 끄는 동안 앱 창이 듣는다 */
export const onPopOver = (cb: (o: PopOver) => void): (() => void) => hearWhile((m) => 'over' in m && cb(m.over))

/** 앱 창에 놓인 떼어 낸 창에게 돌아오라고 한다 */
export const callBack = (id: string): void => tell({ back: id })

export const onCallBack = (p: PopTarget, cb: () => void): (() => void) => hearWhile((m) => 'back' in m && m.back === popId(p) && cb())

/** 앱 창을 앞으로 가져와 그 화면을 연다 */
export async function openInApp(route: unknown): Promise<void> {
  if (inTauri) await deskOpenApp(route)
  else tell({ route })
}

const RUN_DRAFT = 'run:'
const TELL_AFTER_MS = 120

/** Run 에 쓰던 글을 창끼리 같게 둔다. 떼어 낸 창은 `ask` 로 앱 창에서 쓰던 글을 받아 시작한다 */
export async function shareDrafts(opts: { ask?: string; onRoute?: (route: unknown) => void }): Promise<void> {
  const later = new Map<string, () => void>()
  onDraft((key) => {
    if (!key.startsWith(RUN_DRAFT)) return
    const send = later.get(key) ?? debounce(() => tell({ draft: key, text: peekDraft(key) }), TELL_AFTER_MS)
    later.set(key, send)
    send()
  })
  await hear((m) => {
    if ('draft' in m) fillDraft(m.draft, m.text)
    else if ('ask' in m) peekDraft(m.ask) && tell({ draft: m.ask, text: peekDraft(m.ask) })
    else if ('route' in m) opts.onRoute?.(m.route)
  })
  // 듣기 전에 물으면 답을 놓치고, 빈 입력이 앱 창에서 쓰던 글을 덮는다
  if (opts.ask) tell({ ask: opts.ask })
}
