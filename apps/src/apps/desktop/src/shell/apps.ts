// 앱 등록소: 화면마다 이름 · 아이콘 · 색 · 자리를 여기 한 줄로 적는다. 사이드바 · ⌘K · 설정 · 오류 도움이 이것만 읽고, 순서가 사이드바의 순서다.
// 화면을 더하려면 여기 한 줄과 `screens/registry.ts` 한 줄(그리는 컴포넌트)을 더한다. 등록소는 컴포넌트를 부르지 않는다: 화면들이 `nav.ts` 를 거쳐 이 파일을 부른다.
import type { TileColor } from '@tting-task-manager/ui'
import { Briefcase, CircleHelp, Folder, ListChecks, type LucideIcon, Mail, MessageSquare, MessagesSquare, Monitor, NotebookPen, Puzzle, Settings, Store, Sun, Users, Waypoints, Zap } from 'lucide-react'
import type { MsgKey } from '../i18n'

/** 사이드바의 묶음. 없으면 사이드바에 나오지 않는다 (탭이나 다른 화면에서 연다) */
type Side = 'top' | 'explorer' | 'extensions' | 'bottom'

interface AppDef {
  id: string
  label: MsgKey
  icon: LucideIcon
  tile?: TileColor
  side?: Side
  /** 설정 → 모양에서 끌 수 있다 */
  optional?: boolean
}

export const APPS = [
  { id: 'today', label: 'shell.nav_today', icon: Sun, tile: 'amber', side: 'top' },
  { id: 'tasks', label: 'shell.nav_tasks', icon: ListChecks, tile: 'coral', side: 'explorer' },
  { id: 'rooms', label: 'shell.nav_rooms', icon: MessagesSquare, tile: 'green' },
  { id: 'explorer', label: 'shell.view_explorer', icon: Folder, tile: 'blue' },
  { id: 'chats', label: 'shell.nav_chats', icon: MessageSquare, tile: 'green', side: 'explorer' },
  { id: 'note', label: 'shell.nav_note', icon: NotebookPen, tile: 'amber', side: 'explorer', optional: true },
  { id: 'mail', label: 'shell.nav_mail', icon: Mail, tile: 'blue', side: 'explorer', optional: true },
  { id: 'people', label: 'shell.nav_people', icon: Users, tile: 'rose', side: 'explorer', optional: true },
  { id: 'trigger', label: 'shell.nav_trigger', icon: Zap, tile: 'teal', side: 'explorer', optional: true },
  { id: 'graph', label: 'shell.nav_graph', icon: Waypoints, side: 'explorer', optional: true },
  { id: 'computers', label: 'shell.nav_computers', icon: Monitor, side: 'explorer', optional: true },
  { id: 'plugins', label: 'shell.nav_plugins', icon: Puzzle, side: 'extensions' },
  { id: 'plugin', label: 'shell.nav_plugins', icon: Puzzle },
  { id: 'market', label: 'shell.nav_market', icon: Store, tile: 'coral' },
  { id: 'work', label: 'shell.work_title', icon: Briefcase },
  { id: 'help', label: 'shell.nav_help', icon: CircleHelp, side: 'bottom' },
  { id: 'settings', label: 'shell.nav_settings', icon: Settings, tile: 'ink', side: 'bottom' },
] as const satisfies readonly AppDef[]

export type ScreenId = (typeof APPS)[number]['id']

const BY_ID = new Map<string, AppDef>(APPS.map((a) => [a.id, a]))

export const appOf = (id: ScreenId): AppDef => BY_ID.get(id)!
export const isScreen = (s: string): s is ScreenId => BY_ID.has(s)

/** 사이드바의 한 묶음에 드는 화면 (꺼 둔 것도 든다) */
export const sideApps = (side: Side): ScreenId[] => APPS.filter((a) => 'side' in a && a.side === side).map((a) => a.id)

/** 설정 → 모양에서 끌 수 있는 화면 */
export const OPTIONAL: ScreenId[] = APPS.filter((a) => 'optional' in a).map((a) => a.id)

/** 꺼 둔 화면 가운데 정말 끌 수 있는 것만. `config.yml` 은 사람이 손으로도 고친다 */
export const turnedOff = (off: readonly string[] | undefined): ScreenId[] => OPTIONAL.filter((id) => off?.includes(id))
