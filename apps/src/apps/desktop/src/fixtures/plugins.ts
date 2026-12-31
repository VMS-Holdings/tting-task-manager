// 고정 자료: 플러그인 (레지스트리 registry-v5 모양 · hello 설치됨 · daily_article 미설치)
import type { PluginAbout, PluginCatalog, PluginCatalogItem, PluginChange, PluginFrom, PluginGrantState, PluginInstallResult, PluginItem, PluginPermissions, PluginSource, PluginView } from '../api-types'
import { getLang, t, type MsgKey } from '../i18n'
import { ACTION_SCOPES, openMethods } from '../screens/plugins/model'
import WINDOW_MANIFEST from '../../../../plugins/window/plugin.json'
import { PLUGIN_SOURCES, PLUGIN_UPDATE, PLUGIN_VIEWS } from './data'
import { SETTINGS } from './system'
import { FixtureError, type Handlers } from './types'
import { changed } from './changed'

const NONE: PluginPermissions = { network: [], filesystem: ['data'], run: [] }
const DAILY: PluginPermissions = { network: ['*'], filesystem: ['data', 'vault:write'], run: ['edge-tts', 'ffmpeg'] }
const PLATFORMS = ['linux-arm64', 'linux-x64', 'macos-arm64', 'macos-x64', 'windows-x64']

const WINDOW_SCOPES = WINDOW_MANIFEST.permissions.app
const WINDOW_METHODS = openMethods(WINDOW_SCOPES)
const WINDOW_VIEWS = (slot: string): PluginView[] =>
  WINDOW_MANIFEST.contributes.views
    .filter((v) => v.slot === slot)
    .map((v) => ({ key: `window.${v.id}`, plugin: 'window', id: v.id, builtin: true, label: t(v.label.replace(/^\$t:/, '') as MsgKey), icon: v.icon, order: v.order, replaces: null }))

const hello = (): PluginItem => ({
  id: 'hello',
  name: 'Hello',
  description: 'The smallest tting-task-manager plugin: a greeting command, a screen and an MCP tool.',
  category: 'common',
  publisher: 'tting official',
  version: '0.1.1',
  installed: true,
  dev: false,
  active: true,
  enabled: true,
  update: null,
  update_error: null,
  error: null,
  delisted: null,
  menu: { section: 'tools', label: 'Hello' },
  tile: 'amber',
  slots: [],
  ui: 'ui/index.html',
  settings: [
    { key: 'greeting', type: 'text', label: 'Greeting', description: 'Leave empty to use the greeting of your language.', options: [], default: '', maxLength: 40 },
    { key: 'loud', type: 'toggle', label: 'Shout', description: 'Write the greeting in capital letters.', options: [], default: false },
  ],
  values: { greeting: '', loud: false },
  secrets: [],
  methods: ['greet'],
  skills: ['greet'],
  mcp: {
    name: 'hello',
    commands: {
      claude: 'claude mcp add --scope user tting-task-manager-hello -- tting-task-manager plugin-mcp hello',
      codex: 'codex mcp add tting-task-manager-hello -- tting-task-manager plugin-mcp hello',
      gemini: 'gemini mcp add --scope user tting-task-manager-hello tting-task-manager plugin-mcp hello',
      generic: '{"mcpServers":{"tting-task-manager-hello":{"command":"tting-task-manager","args":["plugin-mcp","hello"]}}}',
    },
  },
  permissions: NONE,
  requires: { plugins: [], mcp: [] },
  platforms: PLATFORMS,
})

const daily = (version: string | null): PluginItem => ({
  ...hello(),
  id: 'daily_article',
  name: 'Daily Article',
  description: 'Turns new posts from the blogs you follow into a short read and a one-minute vertical video in your language.',
  category: 'leisure',
  version,
  menu: { section: 'tools', label: 'Daily Article' },
  permissions: DAILY,
  skills: [],
  mcp: null,
  settings: [],
  values: {},
})

const installed = new Map<string, PluginItem>([['hello', hello()]])
if (PLUGIN_UPDATE) installed.set('daily_article', { ...daily('0.2.2'), update: '0.3.2' })

const NOTES: Record<string, [version: string, released_at: string, notes: string | null, needs_app?: string][]> = {
  daily_article: [
    ['0.4.0', '2026-12-24T02:00:00Z', '- Shorts can be made from a video.', '9.0.0'],
    ['0.3.2', '2026-12-23T10:26:49Z', '- A reason that says nothing (the model once answered `x`) counts as missing: that blog is asked about again.'],
    ['0.3.1', '2026-12-23T10:04:53Z', '- Every blog that is found has a reason now.\n- The number of posts shows on every line.\n- The first page of a blog such as [distill.pub](https://distill.pub) is added as a blog.'],
    ['0.3.0', '2026-12-23T09:10:26Z', '- Write what you want to follow and matching blogs are looked up. Only the ones you tick are added.'],
    ['0.2.2', '2026-12-21T01:25:34Z', '- The plugin reads the files, folders and language the app gives it.'],
    ['0.1.0', '2026-12-13T17:33:44Z', null],
  ],
  hello: [
    ['0.1.1', '2026-12-13T16:22:03Z', '- The greeting follows the language of the app.'],
    ['0.1.0', '2026-12-13T15:57:32Z', '- First version.'],
  ],
}
const changesOf = (id: string): PluginChange[] => {
  const p = installed.get(id)
  const rows = NOTES[id] ?? []
  const at = rows.findIndex(([v]) => v === p?.version)
  return rows.map(([version, released_at, notes, needs_app], i) => ({
    version,
    released_at,
    notes,
    url: `https://github.com/VMS-Holdings/tting-task-manager-plugin/releases/tag/${id}-v${version}`,
    installed: i === at,
    new: !!p?.update && i < at && !needs_app,
    needs_app: needs_app ?? null,
  }))
}
const UPDATE_REFUSED = { code: 'unavailable', key: 'server.error.plugin_download_failed', vars: { id: 'daily_article' }, message: 'connection reset' }
let updateTried = false
let consentAsked = false
const planOf = (p: PluginItem): PluginItem['update_plan'] => {
  if (!p.update || !p.enabled || !SETTINGS.plugins?.auto_update) return null
  return consentAsked ? 'consent' : 'auto'
}

/** `?seed=views`: Hello 가 화면마다 보기를 하나 더하고, 사람 화면은 원래 보기도 바꾸려 한다 */
const addedViews = (slot: string): PluginView[] => {
  if (!PLUGIN_VIEWS) return []
  const added = { key: `hello.${slot}`, plugin: 'hello', id: 'extra', builtin: false, label: 'Hello view', icon: null, order: 90, replaces: null }
  return slot === 'people.view' ? [added, { ...added, key: 'hello.swap', id: 'swap', label: 'Hello people', replaces: 'window.people' }] : [added]
}
const chosen: Record<string, string> = {}
const grants = new Map<string, PluginGrantState>()
const grantOf = (id: string, scope: string): PluginGrantState =>
  grants.get(`${id}/${scope}`) ?? (ACTION_SCOPES.includes(scope) ? 'screen' : scope.startsWith('memory:') ? 'ask' : 'allow')

/** 소개와 영상이 없는 플러그인 */
const plain = (id: string, name: string, description: string, category: string, apps: string[]): PluginCatalogItem => ({
  id,
  name,
  description,
  category,
  publisher: 'tting official',
  channel: 'stable',
  latest: '0.1.0',
  size: 120_000,
  available: true,
  platforms: PLATFORMS,
  apps,
  installed: null,
})

const CATALOG: PluginCatalog = {
  items: [
    {
      id: 'daily_article',
      name: 'Daily Article',
      description: 'Turns new posts from the blogs you follow into a short read and a one-minute vertical video in your language.',
      category: 'leisure',
      publisher: 'tting official',
      channel: 'stable',
      latest: PLUGIN_UPDATE ? '0.3.2' : '0.1.1',
      about: true,
      size: 3653749,
      available: true,
      platforms: PLATFORMS,
      apps: ['tting-task-manager'],
      short: true,
      tile: 'amber',
      headline: 'The blogs you follow, read in a minute',
      installed: null,
    },
    {
      id: 'hello',
      name: 'Hello',
      description: 'The smallest tting-task-manager plugin: a greeting command, a screen and an MCP tool.',
      category: 'common',
      publisher: 'tting official',
      channel: 'stable',
      latest: '0.1.1',
      about: true,
      size: 211423,
      available: true,
      platforms: PLATFORMS,
      apps: ['tting-task-manager', 'tting-os'],
      installed: '0.1.1',
    },
    plain('trip_planner', 'Trip Planner', 'Puts the places you save into a day-by-day plan.', 'leisure', ['tting-os', 'tting-task-manager']),
    plain('grocery_list', 'Grocery List', 'Sorts what you write down by aisle.', 'home', ['tting-os', 'tting-task-manager']),
  ],
  delisted: [],
  registry: { repo: 'VMS-Holdings/tting-task-manager-plugin', serial: 5, generated_at: '2026-12-13T18:38:27Z', fetched_at: '2026-12-14T00:00:00Z', platform: 'macos-arm64', stale: null },
}

/** 등록할 수 있는 저장소. 비공개이고, 하나는 묶음을 아직 올리지 않았다. 다른 주소는 볼 수 없다고 답한다 */
const TEAM = 'acme/team-plugins'
const consentOf = (id: string) => `consent-${id}`
const teamPlugin = (id: string, name: string, description: string, latest: string | null): PluginCatalogItem => ({
  id,
  from: { repo: TEAM },
  name,
  description,
  category: 'productivity',
  publisher: null,
  channel: 'stable',
  latest,
  size: latest ? 48211 : null,
  available: !!latest,
  unavailable: latest ? null : 'no_build',
  platforms: latest ? PLATFORMS : [],
  installed: null,
})
const TEAM_ITEMS = [teamPlugin('standup', 'Standup', 'Collects what each person did yesterday into one note.', '1.2.0'), teamPlugin('release_desk', 'Release Desk', 'Shows what is waiting to be released.', null)]
const TEAM_SOURCE: PluginSource = { repo: TEAM, branch: null, private: true, read_at: '2026-12-30T01:00:00Z', problems: [], error: null }
const sources: PluginSource[] = PLUGIN_SOURCES ? [TEAM_SOURCE] : []

const install = (id: string, name: string, description: string, version: string, from: PluginFrom | null, permissions: PluginPermissions, consent: string | undefined): PluginInstallResult => {
  if (consent !== consentOf(id)) return { status: 'consent_required', id, version, name, from, kept_data: false, permissions, requires: { plugins: [], mcp: [] }, consent: consentOf(id) }
  installed.set(id, { ...daily(version), id, from, name, description, publisher: from ? null : 'tting official', menu: { section: 'tools', label: name }, permissions })
  changed('plugins')
  return { status: 'installed', id, version }
}

/** 소개 그림 자리: 이름과 밝기를 적은 그림 */
export const samplePicture = (label: string, hue: number): string =>
  `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 600"><rect width="960" height="600" fill="hsl(${hue} 45% 62%)"/><text x="480" y="320" font-family="sans-serif" font-size="56" fill="white" text-anchor="middle">${label}</text></svg>`)}`

/** 파란 화면 2초, 54 × 96 */
const SHORT = 'GkXfo59ChoEBQveBAULygQRC84EIQoKEd2VibUKHgQJChYECGFOAZwEAAAAAAALiEU2bdLpNu4tTq4QVSalmU6yBoU27i1OrhBZUrmtTrIHWTbuMU6uEElTDZ1OsggEjTbuMU6uEHFO7a1OsggLM7AEAAAAAAABZAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAVSalmsCrXsYMPQkBNgIxMYXZmNjIuMy4xMDBXQYxMYXZmNjIuMy4xMDBEiYhAn0AAAAAAABZUrmvIrgEAAAAAAAA/14EBc8WI9w5UJic3u9ucgQAitZyDdW5kiIEAhoVWX1ZQOIOBASPjg4QL68IA4JCwgTa6gWCagQJVsIRVuYEBElTDZ/tzc59jwIBnyJlFo4dFTkNPREVSRIeMTGF2ZjYyLjMuMTAwc3PWY8CLY8WI9w5UJic3u9tnyKFFo4dFTkNPREVSRIeUTGF2YzYyLjExLjEwMCBsaWJ2cHhnyKFFo4hEVVJBVElPTkSHkzAwOjAwOjAyLjAwMDAwMDAwMAAfQ7Z1QSPngQCjxoEAAIAwBACdASo2AGAAAEcIhYWIhYSIAgICdaoD+AP6AgbybNPqHDhw4cOHDhkA/uns//7sKe6cZ//uwv/8jfx86N/5DICjloEAyADRAQABEBAAGAAYWC/0AAiP8ACjloEBkADRAQABEBAAGAAYWC/0AAiP8ACjloECWADRAQABEBAAGAAYWC/0AAiP8ACjloEDIADRAQABEBAAGAAYWC/0AAiP8ACjloED6ADRAQABEBAAGAAYWC/0AAiP8ACjloEEsADRAQABEBAAGAAYWC/0AAiP8ACjloEFeADRAQABEBAUYABhYL/QACI/wACjloEGQADRAQABEBAAGAAYWC/0AAiP8ACjloEHCADRAQABEBAAGAAYWC/0AAiP8AAcU7trkbuPs4EAt4r3gQHxggGj8IED'

const ABOUT: Record<string, PluginAbout> = {
  hello: {
    icon: 'hand',
    screens: [{ image: 'greet', title: 'Greeting', body: 'Type a name and it says hello.' }],
    good: [],
    steps: [{ image: 'step-greet', title: 'Type a name', body: 'Press Greet to see the greeting.' }],
    flow: null,
  },
  daily_article: {
    icon: 'newspaper',
    screens: [
      { image: 'list', title: 'List', body: 'New posts pile up as short videos.' },
      { image: 'read', title: 'Read', body: 'A summary and a short read.' },
      { image: 'video', title: 'Video', body: 'The key points as scenes.' },
    ],
    good: [
      { image: 'good-read', title: 'Read it in your language', body: 'Posts in other languages too.' },
      { image: 'good-video', title: 'Or watch it', body: 'About a minute each.' },
      { image: 'good-auto', title: 'Every morning', body: 'It checks the blogs for you.' },
    ],
    steps: [
      { image: 'step-add', title: 'Add a blog', body: 'Paste its address.' },
      { image: 'step-list', title: 'Pick a post', body: 'New ones arrive every morning.' },
      { image: 'step-save', title: 'Keep what matters', body: 'Save it to your vault.' },
    ],
    flow: {
      from: [{ title: 'Blog address', body: 'With an RSS feed' }],
      work: [{ title: 'Checks for new posts' }, { title: 'Rewrites them in short', ai: true }, { title: 'Makes a video' }],
      to: [{ title: 'Short read' }, { title: 'One-minute video', body: 'MP4' }],
    },
  },
}

export default {
  'plugins.list': () => ({ items: [...installed.values()].map((p) => ({ ...p, update_plan: planOf(p) })), dev: false }),
  'plugins.catalog': () => ({
    ...CATALOG,
    items: [...CATALOG.items, ...(sources.length ? TEAM_ITEMS : [])].map((i) => ({ ...i, installed: installed.get(i.id)?.version ?? null })),
    sources: [...sources],
  }),
  'plugins.add_source': async ({ address }) => {
    await new Promise((r) => setTimeout(r, 300))
    const repo = address.trim().replace(/^https:\/\/github\.com\//, '')
    if (!/^[\w-]+\/[\w.-]+$/.test(repo)) throw new FixtureError('invalid', 'not a GitHub repository address', 'server.error.plugin_source_address')
    if (repo !== TEAM) throw new FixtureError('not_found', `${repo}: 404 Not Found`, 'server.error.plugin_source_no_access', { repo })
    if (sources.length) throw new FixtureError('conflict', `${repo} is already a plugin source`, 'server.error.plugin_source_exists', { repo })
    sources.push(TEAM_SOURCE)
    changed('plugins')
    return { repo }
  },
  'plugins.remove_source': () => {
    sources.length = 0
    changed('plugins')
    return { ok: true }
  },
  // 이름에 pack 이 들면 플러그인이 둘 든 파일이다
  'plugins.install_file': ({ path, id, consent }) => {
    const file = path.split('/').pop() || path
    const items = [
      { id: 'counter', version: '0.3.0', name: 'Counter', description: 'Counts what you count.', installed: null },
      { id: 'timer', version: '0.1.0', name: 'Timer', description: 'Rings when it is time.', installed: null },
    ]
    if (!id && file.includes('pack')) return { status: 'choose', items }
    const p = items.find((i) => i.id === id) ?? items[0]!
    return install(p.id, p.name, p.description, p.version, { file }, NONE, consent)
  },
  'plugins.about': ({ id }) => ABOUT[id] ?? null,
  'plugins.about_short': () => ({ type: 'video/webm', data: SHORT }),
  'plugins.about_image': ({ id, name }) => ({ url: samplePicture(`${id} · ${name}`, name.endsWith('dark') ? 260 : 20) }),
  'plugins.install': ({ id, repo, consent }) => {
    const c = (repo ? TEAM_ITEMS : CATALOG.items).find((i) => i.id === id)
    if (!c) throw new FixtureError('not_found', `plugin ${id} is not in the registry`)
    return install(id, c.name, c.description, c.latest ?? '', c.from ?? null, id === 'daily_article' ? DAILY : NONE, consent)
  },
  'plugins.changes': ({ id }) => ({ items: changesOf(id) }),
  'plugins.update': async ({ id, consent }) => {
    const p = installed.get(id)
    if (!p) throw new FixtureError('not_found', `plugin ${id} is not installed`)
    if (!p.update) return { status: 'current', id, version: p.version ?? null }
    await new Promise((r) => setTimeout(r, 300))
    if (!updateTried) {
      updateTried = true
      installed.set(id, { ...p, update_error: UPDATE_REFUSED })
      changed('plugins')
      throw new FixtureError(UPDATE_REFUSED.code, UPDATE_REFUSED.message, UPDATE_REFUSED.key, UPDATE_REFUSED.vars)
    }
    installed.set(id, { ...p, update_error: null })
    consentAsked = true
    changed('plugins')
    if (consent !== consentOf(id)) return { status: 'consent_required', id, version: p.update, name: p.name, permissions: DAILY, requires: { plugins: [], mcp: [] }, consent: consentOf(id) }
    installed.set(id, { ...p, version: p.update, update: null, update_error: null })
    changed('plugins')
    return { status: 'installed', id, version: p.update }
  },
  'plugins.toggle': ({ id, enabled }) => {
    const p = installed.get(id)
    if (p) installed.set(id, { ...p, enabled })
    changed('plugins')
    return { ok: true }
  },
  'plugins.remove': ({ id }) => {
    installed.delete(id)
    changed('plugins')
    return { ok: true }
  },
  'plugins.configure': ({ id, key, value }) => {
    const p = installed.get(id)
    if (!p) throw new FixtureError('not_found', id)
    const values = { ...p.values, [key]: value }
    installed.set(id, { ...p, values })
    changed('plugins')
    return { id, values, revision: 'r-0008' }
  },
  'plugins.set_secret': () => ({ ok: true }),
  'plugins.delete_secret': () => ({ ok: true }),
  'plugins.call': ({ method, args }) => (method === 'greet' ? { text: `Hello, ${(args as { name?: string })?.name ?? 'everyone'}!` } : null),
  'plugins.frame': ({ id, view }) => {
    if (id === 'window')
      return { id, name: 'Explorer', view: view ?? null, scopes: WINDOW_SCOPES, entry: 'index.html', version: '0.1.0', dev: false, lang: new URLSearchParams(location.search).get('lang') ?? getLang(), dir: 'ltr', locale_messages: {}, builtin: true, files: false }
    const p = installed.get(id)
    if (!p) throw new FixtureError('not_found', `plugin ${id} is not running`)
    return { id, name: p.name, view: view ?? null, scopes: p.permissions?.app ?? [], entry: 'index.html', version: p.version ?? '', dev: false, lang: 'en', dir: 'ltr', locale_messages: {} }
  },
  'plugins.views': ({ slot }) => ({
    items: [...WINDOW_VIEWS(slot), ...addedViews(slot)],
    chosen: { ...chosen },
  }),
  'plugins.choose_view': ({ view, use }) => {
    if (use) chosen[view] = use
    else delete chosen[view]
    changed('plugins')
    return { ok: true }
  },
  'plugins.permissions': ({ id }) => {
    const p = installed.get(id)
    if (!p) throw new FixtureError('not_found', `plugin ${id} is not installed`)
    return {
      items: (p.permissions?.app ?? []).map((scope) => ({
        scope,
        action: ACTION_SCOPES.includes(scope),
        state: grantOf(id, scope),
        choices: ACTION_SCOPES.includes(scope) ? (['screen', 'deny'] as const) : (['allow', 'deny'] as const),
        reason: null,
      })),
    }
  },
  'plugins.grant': ({ id, scope, state }) => {
    if (state) grants.set(`${id}/${scope}`, state)
    else grants.delete(`${id}/${scope}`)
    changed('plugins')
    return { ok: true }
  },
  'plugins.save_file': ({ file }) => {
    const name = file.split('/').pop() ?? file
    return { path: `/fixture/Downloads/${name}`, name }
  },
  'plugins.host_call': async ({ id, method, args }) => {
    if (id !== 'window' || !WINDOW_METHODS.has(method)) throw new FixtureError('forbidden', `plugin ${id}: ${method} is not available in fixture mode`)
    const { fixtureTransport } = await import('./index')
    const env = await fixtureTransport.call(method, args)
    if (!env.ok) throw new FixtureError(env.error.code, env.error.message)
    return env.value
  },
} satisfies Handlers
