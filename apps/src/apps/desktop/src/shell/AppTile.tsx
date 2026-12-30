// 앱 아이콘 하나: 색 바탕 위의 흰 그림. 화면마다 정해 둔 색을 쓰고, 플러그인은 plugin.json 의 `app.tile` 을 쓴다.
import { cn, type TileColor } from '@tting-task-manager/ui'
import type * as React from 'react'
import type { ScreenId } from './nav'

/** Tailwind 가 읽도록 클래스 이름을 그대로 적는다 */
const COLORS: Record<TileColor, string> = {
  amber: 'from-app-amber/75 to-app-amber',
  coral: 'from-app-coral/75 to-app-coral',
  green: 'from-app-green/75 to-app-green',
  blue: 'from-app-blue/75 to-app-blue',
  teal: 'from-app-teal/75 to-app-teal',
  rose: 'from-app-rose/75 to-app-rose',
  slate: 'from-app-slate/75 to-app-slate',
  ink: 'from-app-ink/75 to-app-ink',
}

const SCREEN_COLORS: Partial<Record<ScreenId, TileColor>> = {
  today: 'amber',
  tasks: 'coral',
  rooms: 'green',
  chats: 'green',
  explorer: 'blue',
  note: 'amber',
  mail: 'blue',
  people: 'rose',
  trigger: 'teal',
  market: 'coral',
  settings: 'ink',
}

export const screenColor = (s: ScreenId): TileColor => SCREEN_COLORS[s] ?? 'slate'

const SIZE = {
  sm: 'size-5 rounded-sm [&>svg]:size-3',
  md: 'size-10 rounded-lg [&>svg]:size-5',
  lg: 'size-14 rounded-xl [&>svg]:size-7',
}

export function AppTile({ color = 'slate', size = 'sm', children }: { color?: TileColor | null; size?: keyof typeof SIZE; children: React.ReactNode }) {
  return (
    <span aria-hidden data-tile={color ?? 'slate'} className={cn('inline-flex shrink-0 items-center justify-center bg-linear-to-b text-paper shadow-card', COLORS[color ?? 'slate'], SIZE[size])}>
      {children}
    </span>
  )
}
