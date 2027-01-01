// 플러그인마다의 색. Tailwind 가 읽도록 클래스 이름을 그대로 적는다
import type { TileColor } from '@tting-task-manager/ui'
import { type Entry, tileNameOf } from './model'

interface Tile {
  solid: string
  /** 소개 영상의 바탕과 같은 옅은 색 */
  ground: string
}

const TILES: Record<TileColor, Tile> = {
  amber: { solid: 'bg-app-amber', ground: 'bg-app-amber/16' },
  coral: { solid: 'bg-app-coral', ground: 'bg-app-coral/16' },
  green: { solid: 'bg-app-green', ground: 'bg-app-green/16' },
  blue: { solid: 'bg-app-blue', ground: 'bg-app-blue/16' },
  teal: { solid: 'bg-app-teal', ground: 'bg-app-teal/16' },
  rose: { solid: 'bg-app-rose', ground: 'bg-app-rose/16' },
  slate: { solid: 'bg-app-slate', ground: 'bg-app-slate/16' },
  ink: { solid: 'bg-app-ink', ground: 'bg-app-ink/16' },
}

/** 이 앱이 모르는 색이면 `slate` */
export function tileColor(e: Entry): TileColor {
  const name = tileNameOf(e)
  return name in TILES ? (name as TileColor) : 'slate'
}

export const tileFor = (e: Entry): Tile => TILES[tileColor(e)]
