// 파일 화면의 순수 계산: 공유한 폴더 아래 자리의 경로 조각, 보일 줄, 크기 글, 고르기, 새 이름, 파일을 여는 플러그인.
import type { DiskEntry, PluginItem } from '../../api-types'
import type { Route } from '../../shell/nav'

/** 이 파일을 여는 켜진 플러그인. `slides.md` 처럼 점이 든 선언은 이름 끝으로 보고 확장자보다 먼저 맞춘다 */
export function pluginForFile(name: string, plugins: readonly PluginItem[]): string | null {
  const lower = name.toLowerCase()
  const on = plugins.filter((p) => p.enabled && p.ui)
  const ends = (long: boolean) => on.find((p) => p.app?.files.some((f) => f.includes('.') === long && lower.endsWith(`.${f}`) && lower.length > f.length + 1))
  return (ends(true) ?? ends(false))?.id ?? null
}

/** 플러그인 화면에 공유한 폴더(`tab`)와 그 아래 파일(`doc`)을 싣는다. `seq` 가 달라야 같은 파일을 다시 열어도 칸이 안다 */
export const fileRoute = (plugin: string, root: string, path: string, seq?: number): Route => ({ screen: 'plugin', key: plugin, tab: root, doc: path, ...(seq ? { seq } : {}) })

/** 자리를 위에서부터 한 칸씩: `src/billing` → `src`, `src/billing` */
export function trail(dir: string): { name: string; dir: string }[] {
  const parts = dir.split('/').filter(Boolean)
  return parts.map((name, i) => ({ name, dir: parts.slice(0, i + 1).join('/') }))
}

export const childDir = (dir: string, name: string): string => (dir ? `${dir}/${name}` : name)

export const shown = (items: DiskEntry[], hidden: boolean): DiskEntry[] => (hidden ? items : items.filter((i) => !i.hidden))

const UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte'] as const
const STEP = 1024

/** 사람이 읽는 크기. 1024 단위, 소수 한 자리 */
export function sizeText(bytes: number, lang: string): string {
  let n = bytes
  let u = 0
  while (n >= STEP && u < UNITS.length - 1) {
    n /= STEP
    u++
  }
  return new Intl.NumberFormat(lang, { style: 'unit', unit: UNITS[u], unitDisplay: 'short', maximumFractionDigits: u ? 1 : 0 }).format(n)
}

/** 같은 이름이 있으면 `이름 2`, `이름 3` … 가운데 비어 있는 첫 이름 (확장자는 지킨다) */
export function freeName(name: string, taken: readonly string[]): string {
  if (!taken.includes(name)) return name
  const dot = name.lastIndexOf('.')
  const [stem, ext] = dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, '']
  for (let n = 2; ; n++) {
    const next = `${stem} ${n}${ext}`
    if (!taken.includes(next)) return next
  }
}

export type Pick = 'one' | 'toggle' | 'range'

/** 누른 줄과 보조 키로 고른 것을 정한다. `anchor` 는 범위의 시작 */
export function picked(order: readonly string[], now: ReadonlySet<string>, anchor: string | null, name: string, how: Pick): Set<string> {
  if (how === 'toggle') {
    const next = new Set(now)
    if (!next.delete(name)) next.add(name)
    return next
  }
  const [a, b] = [order.indexOf(anchor ?? name), order.indexOf(name)]
  if (how === 'range' && a >= 0 && b >= 0) return new Set(order.slice(Math.min(a, b), Math.max(a, b) + 1))
  return new Set([name])
}

/** 화살표 키로 옮겨 갈 줄. 끝에서는 그 자리에 머문다 */
export function stepped(order: readonly string[], from: string | null, key: string, columns: number): string | null {
  if (!order.length) return null
  const at = from ? order.indexOf(from) : -1
  if (at < 0) return order[0]!
  const by = key === 'ArrowLeft' ? -1 : key === 'ArrowRight' ? 1 : key === 'ArrowUp' ? -columns : key === 'ArrowDown' ? columns : 0
  const to = at + by
  return order[to >= 0 && to < order.length ? to : at]!
}
