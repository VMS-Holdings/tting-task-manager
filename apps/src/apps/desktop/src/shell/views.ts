// heading 의 탭(할 일을 보는 세 가지 보기)과 숫자 키로 가는 자리 넷. 탭마다 보일 화면을 `on` 에 적는다: 다른 메뉴에서는 나오지 않는다.
import type { MsgKey } from '../i18n'
import { go, peekRoute, replace, rewind, type Route, type ScreenId } from './nav'

export type ViewId = 'tasks' | 'chatting' | 'explorer'
export type PlaceId = 'today' | ViewId

const TASK_SCREENS: readonly ScreenId[] = ['tasks', 'rooms', 'explorer']

export const VIEWS: { id: ViewId; label: MsgKey; on: readonly ScreenId[] }[] = [
  { id: 'tasks', label: 'shell.nav_tasks', on: TASK_SCREENS },
  { id: 'chatting', label: 'shell.view_chatting', on: TASK_SCREENS },
  { id: 'explorer', label: 'shell.view_explorer', on: TASK_SCREENS },
]

/** 이 화면의 heading 에 보일 탭 */
export const viewsOn = (screen: ScreenId) => VIEWS.filter((v) => v.on.includes(screen))

export const PLACES: { id: PlaceId; label: MsgKey; key: string }[] = [{ id: 'today' as const, label: 'shell.nav_today' as const }, ...VIEWS].map(({ id, label }, i) => ({ id, label, key: String(i + 1) }))

/** Explorer 탭을 누르면 여는 폴더 화면 */
export const EXPLORER_HOME: Route = { screen: 'explorer' }

/** 사이드바 묶음 순서. 「할 일」은 heading 의 「할 일」 탭과 같은 화면이다 */
export const SIDE_EXPLORER = ['tasks', 'chats', 'note', 'mail', 'people', 'trigger', 'graph', 'computers'] as const satisfies readonly ScreenId[]
export const SIDE_EXTENSIONS = ['plugins'] as const satisfies readonly ScreenId[]

const SCREEN_OF: Record<ViewId, ScreenId> = { tasks: 'tasks', chatting: 'rooms', explorer: 'explorer' }

export function viewOf(screen: ScreenId): ViewId | null {
  for (const v of VIEWS) if (SCREEN_OF[v.id] === screen) return v.id
  return null
}

/** 마지막 자리 (대화 탭은 고른 방, Explorer 는 보던 폴더, 일반 대화는 고른 대화) */
const last = new Map<ViewId | 'chats', Route>()

/** 고른 일반 대화는 앱을 다시 켜도 다시 연다 */
const CHAT_KEY = 'tting-task-manager.last-chat'
const storage = (f: (s: Storage) => void) => {
  try {
    if (typeof localStorage !== 'undefined') f(localStorage)
  } catch {
    /* 저장 못 해도 이번 실행에는 기억한다 */
  }
}
storage((s) => {
  const session = s.getItem(CHAT_KEY)
  if (session) last.set('chats', { screen: 'chats', session })
})

/** 플러그인마다 보던 자리 */
const inPlugin = new Map<string, string>()
const placeRoute = (id: string, at?: string): Route => ({ screen: 'plugin', key: id, ...(at ? { at } : {}) })

export function remember(r: Route): void {
  if (r.screen === 'plugin' && r.key) inPlugin.set(r.key, r.at ?? '')
  else if (r.screen === 'rooms') last.set('chatting', r)
  else if (r.screen === 'explorer') last.set('explorer', r)
  else if (r.screen === 'chats') {
    last.set('chats', r)
    storage((s) => (r.session ? s.setItem(CHAT_KEY, r.session) : s.removeItem(CHAT_KEY)))
  }
}

export const sideRoute = (s: ScreenId): Route => (s === 'chats' ? (last.get('chats') ?? { screen: s }) : { screen: s })

/** 플러그인 메뉴: 다른 화면에서 누르면 보던 자리, 그 플러그인에서 누르면 첫 화면 */
export const pluginRoute = (id: string, from?: Route): Route => placeRoute(id, from?.screen === 'plugin' && from.key === id ? undefined : inPlugin.get(id))

export type PlaceMove = 'push' | 'replace' | 'back'

/** 플러그인이 제 안에서 옮긴 자리를 앱의 기록에 쌓는다. 안 보이는 동안 옮긴 것은 기억만 한다. 앱의 자리가 바뀌었으면 true */
export function movePlugin(id: string, at: string, move: PlaceMove): boolean {
  const now = peekRoute()
  if (now.screen !== 'plugin' || now.key !== id) return (inPlugin.set(id, at), false)
  const to = placeRoute(id, at)
  if (JSON.stringify(to) === JSON.stringify(now)) return false
  // 바꿔 넣거나 닫아서 앞서 있던 자리로 가는 것은 되감는다: 새로 쌓으면 같은 화면이 두 번 있고, 뒤로 가면 닫은 화면이 다시 열린다
  const closed = (r: Route) => move === 'back' && r.screen === 'plugin' && r.key === id && !!r.at?.startsWith(`${at}/`)
  if (move !== 'push' && rewind(to, closed)) return true
  if (move === 'replace') replace(to)
  else go(to)
  return true
}

/** 고른 대화가 할 일 방으로 옮겨 갔으면 일반 대화가 그 대화를 다시 열지 않게 한다 */
export function forgetChat(): void {
  last.delete('chats')
  storage((s) => s.removeItem(CHAT_KEY))
}

/** Explorer 탭은 늘 폴더 화면을 연다: 다른 화면에서 누르면 보던 폴더, 폴더 화면에서 누르면 맨 위 */
export function goView(v: ViewId, from?: ScreenId): void {
  if (v === 'explorer') return go(from === 'explorer' ? EXPLORER_HOME : (last.get(v) ?? EXPLORER_HOME))
  go(last.get(v) ?? { screen: SCREEN_OF[v] })
}

export function goPlace(p: PlaceId, from?: ScreenId): void {
  if (p === 'today') go({ screen: 'today' })
  else goView(p, from)
}
