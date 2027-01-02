// 플러그인 화면의 순수 계산 (화면 · 시험이 같이 쓴다)
import type { PluginCatalog, PluginCatalogItem, PluginFrameInfo, PluginFrom, PluginItem, PluginView, PluginViews } from '../../api-types'

const SCHEME = 'tting-task-manager-plugin'
/** 개발 전용 VITE_TTING_TASK_MANAGER_LIVE=1 브라우저: Vite 가 plugins.ui_root 로 찾아 낸다 (vite.config.ts) */
export const LIVE_BASE = '/__plugin-ui/'
/** 내장 `window` 의 보기는 앱과 함께 묶여 나가 앱 출처에서 연다 (vite.config.ts 의 plugin-ui 입력) */
export const BUILTIN_BASE = '/plugin-ui/'
/** 정적 UI 주소. 플러그인마다 출처가 갈린다. Windows WebView2 는 커스텀 프로토콜을 `http://<scheme>.` 으로 시작하는 이름으로만 연다 */
export function frameSrc(f: Pick<PluginFrameInfo, 'id' | 'entry' | 'version' | 'builtin' | 'mark'>, platform: string | undefined, live = false): string {
  const path = `${f.entry.split('/').map(encodeURIComponent).join('/')}?v=${encodeURIComponent(f.version)}${f.mark ? `&m=${f.mark}` : ''}`
  if (f.builtin || live) return `${f.builtin ? BUILTIN_BASE : LIVE_BASE}${f.id}/${path}`
  return platform?.startsWith('windows') ? `http://${SCHEME}.${f.id}.localhost/${path}` : `${SCHEME}://${f.id}/${path}`
}

/** 카탈로그와 설치본을 한 줄로 합친 칸 */
export interface Entry {
  /** 칸마다 하나. 주소의 key 로도 쓴다. 설치한 것은 늘 id 와 같다 */
  key: string
  id: string
  /** 공식 저장소 밖에서 온 곳 */
  from: PluginFrom | null
  name: string
  description: string
  category: string
  catalog?: PluginCatalogItem
  installed?: PluginItem
}

/** 온 곳의 이름: 저장소 `owner/name` 이나 파일 이름. 공식 저장소면 null */
export const placeOf = (from: PluginFrom | null | undefined): string | null => from?.repo ?? from?.file ?? null

/** 되는 앱. 저장소 목록이 더 새것이라 먼저 본다 */
export const appsOf = (e: Entry): string[] => (e.catalog?.apps?.length ? e.catalog.apps : (e.installed?.apps ?? []))

const samePlace = (a: PluginFrom | null | undefined, b: PluginFrom | null | undefined): boolean =>
  a?.file || b?.file ? false : (a?.repo ?? '').toLowerCase() === (b?.repo ?? '').toLowerCase()

/** 같은 id 라도 온 곳이 다르면 다른 칸이다. 설치한 것은 그것이 온 곳의 칸에만 붙는다 */
export function mergeEntries(list: PluginItem[], catalog: PluginCatalog | undefined): Entry[] {
  const mine = new Map(list.map((p) => [p.id, p]))
  const out = new Map<string, Entry>()
  for (const c of catalog?.items ?? []) {
    const from = c.from ?? null
    const p = mine.get(c.id)
    const here = !!p && samePlace(p.from, from)
    const key = here || (!from && !p) ? c.id : `${c.id}@${from?.repo ?? catalog?.registry.repo ?? ''}`
    out.set(key, { key, id: c.id, from, name: c.name, description: c.description, category: c.category, catalog: c })
  }
  for (const p of list) {
    const prev = out.get(p.id)
    out.set(p.id, {
      key: p.id,
      id: p.id,
      from: p.from ?? null,
      name: p.name || prev?.name || p.id,
      description: p.description ?? prev?.description ?? '',
      category: prev?.category ?? p.category ?? 'other',
      catalog: prev?.catalog,
      installed: p,
    })
  }
  return [...out.values()]
}

export type PluginDomain = 'personal' | 'business'
/** 목록에 보이는 순서. 서버 manifest.rs 의 CATEGORIES 와 같다 (시험이 맞춰 본다) */
export const CATEGORIES: Record<PluginDomain, readonly string[]> = {
  personal: ['money', 'schedule', 'study', 'career', 'health', 'home', 'leisure', 'content'],
  business: ['common', 'shipping', 'social_enterprise', 'manufacturing', 'public_sector', 'education', 'store'],
}

export interface Shelf {
  domain: PluginDomain | null
  category: string
  entries: Entry[]
}

const KNOWN = Object.values(CATEGORIES).flat()
/** 화면에 쓰는 카테고리. 모르는 것은 `other` */
export const categoryOf = (e: Pick<Entry, 'category'>): string => (KNOWN.includes(e.category) ? e.category : 'other')

/** 카테고리마다 한 묶음. 빈 카테고리는 빼고, 카테고리를 모르는 것은 끝의 `other` 로 모은다 */
export function shelvesOf(entries: Entry[]): Shelf[] {
  const known = (Object.keys(CATEGORIES) as PluginDomain[]).flatMap((domain) =>
    CATEGORIES[domain].map((category): Shelf => ({ domain, category, entries: entries.filter((e) => e.category === category) })),
  )
  const placed = new Set(known.flatMap((s) => s.entries))
  return [...known, { domain: null, category: 'other', entries: entries.filter((e) => !placed.has(e)) }].filter((s) => s.entries.length)
}

/** 묶음마다 하나씩 돌아가며 놓는다. 첫 줄에 한 카테고리만 몰리지 않는다 */
export function mixed(shelves: Shelf[]): Entry[] {
  const longest = Math.max(0, ...shelves.map((s) => s.entries.length))
  return Array.from({ length: longest }, (_, i) => shelves.flatMap((s) => s.entries[i] ?? [])).flat()
}

/** 설치 단추의 상태. 그 플러그인의 설치 요청에 답이 오기까지는 진행 중(installing), 이 컴퓨터에 깔 수 없으면 unavailable */
export function installState(entry: Entry, busy: string | null): 'ready' | 'installing' | 'unavailable' {
  if (!entry.catalog?.available) return 'unavailable'
  return busy === entry.key ? 'installing' : 'ready'
}

const squeeze = (s: string): string => s.toLowerCase().replace(/\s+/g, '')
const hay = (e: Entry, category: string): string => [e.name, e.description, e.catalog?.headline, e.id, placeOf(e.from), e.installed?.publisher ?? e.catalog?.publisher, category].map((x) => squeeze(x ?? '')).join('\n')
const wordsOf = (q: string): string[] => q.trim().split(/\s+/).filter(Boolean).map(squeeze)

/** 플러그인 화면의 검색 칸과 ⌘K 가 같은 글로 찾는다. 낱말이 모두 들어 있으면 맞고, 띄어쓰기는 달라도 된다. `category` 는 화면에 보이는 카테고리 이름 */
export function matchEntry(e: Entry, q: string, category = ''): boolean {
  const text = hay(e, category)
  return wordsOf(q).every((w) => text.includes(w))
}

/** 다 맞는 것이 없을 때 낱말이 하나라도 맞는 것, 많이 맞는 순서로 */
export function nearEntries(entries: Entry[], q: string, category: (e: Entry) => string, most: number): Entry[] {
  const words = wordsOf(q).filter((w) => w.length > 1)
  return entries
    .map((e) => ({ e, n: words.filter((w) => hay(e, category(e)).includes(w)).length }))
    .filter((x) => x.n)
    .sort((a, b) => b.n - a.n)
    .slice(0, most)
    .map((x) => x.e)
}

export interface PluginFilter {
  q: string
  domain: PluginDomain | 'all'
  category: string | null
  app: string
  state: 'all' | 'installed' | 'new'
}
export const NO_FILTER: PluginFilter = { q: '', domain: 'all', category: null, app: 'all', state: 'all' }

/** 검색어 · 분야 · 지원 앱 · 설치 여부로 거른 것. 카테고리는 단추에 남은 수를 보이느라 화면이 따로 거른다 */
export function filterEntries(entries: Entry[], f: PluginFilter, category: (e: Entry) => string): Entry[] {
  const domain = f.domain === 'all' ? null : CATEGORIES[f.domain]
  return entries.filter(
    (e) =>
      (!domain || domain.includes(e.category)) &&
      (f.app === 'all' || appsOf(e).includes(f.app)) &&
      (f.state === 'all' || (f.state === 'installed') === !!e.installed) &&
      matchEntry(e, f.q, category(e)),
  )
}

/** 이름에 검색어가 든 것을 앞에 놓는다 */
export function byName(entries: Entry[], q: string): Entry[] {
  const words = wordsOf(q)
  const hits = (e: Entry) => words.filter((w) => squeeze(e.name).includes(w)).length
  return [...entries].sort((a, b) => hits(b) - hits(a))
}

/** 앱 아이콘 색을 적지 않은 플러그인의 색. 소개 영상을 찍는 쪽(플러그인 레포 scripts/about/film.mjs)의 표와 같다 */
const CATEGORY_TILE: Record<string, string> = {
  money: 'green', schedule: 'blue', study: 'amber', career: 'teal', health: 'rose', home: 'coral', leisure: 'teal', content: 'rose',
  common: 'blue', shipping: 'teal', social_enterprise: 'green', manufacturing: 'slate', public_sector: 'blue', education: 'amber', store: 'coral',
}
/** 서버는 색을 적지 않은 앱의 색을 `slate` 로 채운다. 그때는 카테고리의 색을 쓴다 */
export function tileNameOf(e: Entry): string {
  const app = e.installed?.tile
  return e.catalog?.tile ?? (app === 'slate' ? null : app) ?? CATEGORY_TILE[e.category] ?? 'slate'
}

/** 보기 자리에 보일 탭: 더한 보기는 붙이고, 교체 보기는 사용자가 고른 자리에서만 원래 보기 대신 보인다 */
export function slotTabs(v: PluginViews | undefined): { tab: PluginView; base: PluginView; candidates: PluginView[] }[] {
  const items = v?.items ?? []
  const keys = new Set(items.map((i) => i.key))
  return items
    .filter((i) => !i.replaces || !keys.has(i.replaces))
    .map((base) => {
      const candidates = items.filter((i) => i.replaces === base.key)
      const chosen = candidates.find((c) => c.key === v?.chosen[base.key])
      return { tab: chosen ?? base, base, candidates }
    })
}

/** 범위 → 열리는 앱 RPC (서버 access::SCOPES 와 같다, 시험이 맞춰 본다) */
export const SCOPE_METHODS: Record<string, readonly string[]> = {
  'tasks:read': ['workspaces.list', 'projects.list', 'app.tasks', 'app.item', 'app.today', 'app.search', 'app.scrum', 'app.memos', 'app.notes', 'folders.tree', 'app.made_from'],
  'tasks:write': [
    'app.capture',
    'app.to_task',
    'app.tidy',
    'app.update',
    'app.move',
    'app.decide',
    'app.undo',
    'app.merge',
    'app.scrum_save',
    'app.setup_close',
    'app.starter_close',
    'folders.create',
    'folders.update',
    'folders.move',
    'folders.archive',
    'folders.delete',
    'folders.place',
    'folders.restore_task',
    'folders.cell',
    'folders.kind_create',
    'task_mcp.decide',
  ],
  'today:read': ['app.my_turn', 'app.agenda', 'app.setup', 'app.starter'],
  'runs:read': ['runs.list', 'runs.live', 'runs.place'],
  'chat:read': ['chat.rooms', 'chat.room', 'chat.messages'],
  'chat:write': ['chat.create', 'chat.stop', 'chat.set_model', 'chat.set_done'],
  'notes:read': ['note.tree', 'note.get', 'note.trash', 'note.image', 'note.activity'],
  'notes:write': ['note.create', 'note.save', 'note.move', 'note.delete', 'note.restore', 'note.add_image'],
  'memory:read': ['knowledge.search', 'knowledge.graph', 'knowledge.node', 'knowledge.health', 'knowledge.pending', 'knowledge.check_duplicate', 'knowledge.judge_duplicate', 'task_mcp.received'],
  'memory:write': ['knowledge.review', 'knowledge.resolve', 'knowledge.refresh'],
  'people:read': ['app.people', 'app.timeline', 'app.connections'],
  'people:write': ['app.person_group', 'app.person_id'],
  'models:read': ['agents.overview', 'agents.work'],
  'automations:read': ['schedules.list', 'watch.list', 'jobs.list', 'jobs.history', 'settings.loops'],
  'automations:write': ['schedules.delete', 'watch.add', 'watch.set', 'watch.check_now', 'jobs.delete'],
  'process:read': ['process.list', 'process.detail', 'process.ports', 'process.holders'],
}

/** 사람이 누르는 동작: 범위 이름이 곧 RPC (서버 access::ACTIONS) */
export const ACTION_SCOPES: readonly string[] = [
  'app.finish',
  'app.delete',
  'runs.start',
  'outputs.release',
  'chat.send',
  'note.purge',
  'note.empty_trash',
  'schedules.save',
  'jobs.save',
  'jobs.run_now',
  'runs.start_many',
  'settings.set_loop',
  'process.end',
  'process.slow',
]

/** 되돌릴 수 없거나 밖으로 나가는 동작의 이름. 플러그인이 `asks` 를 정하지 않았을 때만 본다 */
const RISKY = /(^|[._-])(delete|remove|send|approve|publish|pay|submit|purge|clear|reset|empty|cancel|discard|transfer|refund)($|[._-])/

export const asksPerson = (asks: readonly string[] | null | undefined, method: string): boolean =>
  asks ? asks.includes(method) : RISKY.test(method.replace(/([a-z])([A-Z])/g, '$1_$2').toLowerCase())

/** 선언한 범위로 부를 수 있는 RPC */
export function openMethods(scopes: readonly string[]): Set<string> {
  return new Set(scopes.flatMap((s) => (ACTION_SCOPES.includes(s) ? [s] : (SCOPE_METHODS[s] ?? []))))
}

/** 서버 이벤트를 받을 수 있는 범위 (서버 access::event_scope 와 같다) */
export function eventScope(kind: string, scope: string | undefined): string | null {
  if (kind === 'chat' || (kind === 'changed' && scope === 'chat')) return 'chat:read'
  if (kind === 'run') return 'runs:read'
  if (kind !== 'changed') return null
  switch (scope) {
    case 'tasks':
    case 'projects':
    case 'memos':
    case 'scrum':
    case 'folders':
      return 'tasks:read'
    case 'outputs':
    case 'accounts':
    case 'notices':
      return 'today:read'
    case 'runs':
      return 'runs:read'
    case 'note':
    case 'notes':
      return 'notes:read'
    case 'people':
      return 'people:read'
    case 'knowledge':
      return 'memory:read'
    case 'agents':
    case 'settings':
    case 'skills':
      return 'models:read'
    case 'schedules':
    case 'watch':
    case 'jobs':
      return 'automations:read'
    default:
      return null
  }
}

/** 칸에 초점이 있을 때 부모 창에 다시 낼 셸 단축키 (shell/App.tsx 의 전역 단축키) */
export function isShellKey(m: Record<string, unknown>): boolean {
  const key = String(m.key ?? '')
  if (m.metaKey || m.ctrlKey) return ['k', 'K', ',', '/', '[', ']', '=', '+', '-', '_', '0'].includes(key)
  return !m.altKey && (/^[1-9]$/.test(key) || ['z', 'n', 'Escape'].includes(key))
}
