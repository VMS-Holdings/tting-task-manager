import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync } from 'node:fs'
import WINDOW from '../../../../../plugins/window/plugin.json'
import type { PluginFrom } from '../../api-types'
import { ACTION_SCOPES, appsOf, asksPerson, byName, CATEGORIES, categoryOf, type Entry, eventScope, filterEntries, frameSrc, installState, isShellKey, matchEntry, mergeEntries, mixed, nearEntries, NO_FILTER, openMethods, placeOf, SCOPE_METHODS, shelvesOf, slotTabs, tileNameOf } from './model'

describe('plugins', () => {
  it('builds the per-plugin origin for each OS', () => {
    const f = { id: 'hello', entry: 'index.html', version: '0.1.1' }
    expect(frameSrc(f, 'macos-arm64')).toBe('tting-task-manager-plugin://hello/index.html?v=0.1.1')
    expect(frameSrc(f, 'windows-x64')).toBe('http://tting-task-manager-plugin.hello.localhost/index.html?v=0.1.1')
    const origins = ['hello', 'customer_service'].map((id) => new URL(frameSrc({ ...f, id }, 'windows-x64')).origin)
    expect(origins).toEqual(['http://tting-task-manager-plugin.hello.localhost', 'http://tting-task-manager-plugin.customer_service.localhost'])
    expect(frameSrc({ ...f, entry: 'views/folder.html' }, 'macos-arm64', true)).toBe('/__plugin-ui/hello/views/folder.html?v=0.1.1')
    expect(frameSrc({ ...f, id: 'window', builtin: true }, 'windows-x64')).toBe('/plugin-ui/window/index.html?v=0.1.1')
    expect(frameSrc({ ...f, mark: '7' }, 'macos-arm64')).toBe('tting-task-manager-plugin://hello/index.html?v=0.1.1&m=7')
  })

  it('asks the person before what the assistant pressed goes out, by what the plugin marked', () => {
    expect(asksPerson(['orders.place'], 'orders.place')).toBe(true)
    expect(asksPerson(['orders.place'], 'orders.delete')).toBe(false)
    expect(asksPerson([], 'orders.delete')).toBe(false)
    for (const m of ['orders.delete', 'send', 'draftSend', 'bulk_remove', 'page.publish']) expect(asksPerson(null, m)).toBe(true)
    for (const m of ['orders.list', 'sender.get', 'draft.save', 'cleared_items']) expect(asksPerson(undefined, m)).toBe(false)
  })

  it('takes the apps of a plugin from the store first, then from what is installed', () => {
    const e = (catalog?: string[], installed?: string[]) => ({ catalog: catalog && { apps: catalog }, installed: installed && { apps: installed } }) as unknown as Entry
    expect(appsOf(e(['tting-os'], ['tting-os', 'tting-task-manager']))).toEqual(['tting-os'])
    expect(appsOf(e([], ['tting-os']))).toEqual(['tting-os'])
    expect(appsOf(e(undefined, ['tting-os']))).toEqual(['tting-os'])
    expect(appsOf(e())).toEqual([])
  })

  it('adds views and swaps a replaced view only when chosen', () => {
    const v = (key: string, order: number, replaces: string | null = null) => {
      const [plugin = '', id = ''] = key.split('.')
      return { key, plugin, id, builtin: plugin === 'window', label: id, icon: null, order, replaces }
    }
    const items = [v('window.list', 10), v('window.board', 20), v('folders.folder', 40), v('other.list', 50, 'window.list')]
    expect(slotTabs({ items, chosen: {} }).map((x) => [x.tab.key, x.candidates.length])).toEqual([
      ['window.list', 1],
      ['window.board', 0],
      ['folders.folder', 0],
    ])
    expect(slotTabs({ items, chosen: { 'window.list': 'other.list' } })[0]?.tab.key).toBe('other.list')
  })

  it('passes only shell shortcuts up from a frame', () => {
    expect(isShellKey({ key: 'k', metaKey: true })).toBe(true)
    expect(isShellKey({ key: '2' })).toBe(true)
    expect(isShellKey({ key: 'z' })).toBe(true)
    expect(isShellKey({ key: 'c', metaKey: true })).toBe(false)
    for (const key of ['=', '+', '-', '0']) expect(isShellKey({ key, metaKey: true })).toBe(true)
    expect(isShellKey({ key: '-' })).toBe(false)
    expect(isShellKey({ key: 'a' })).toBe(false)
    expect(isShellKey({ key: '2', altKey: true })).toBe(false)
  })

  it('passes only events a plugin may read', () => {
    expect(eventScope('changed', 'tasks')).toBe('tasks:read')
    expect(eventScope('run', undefined)).toBe('runs:read')
    expect(eventScope('changed', 'settings')).toBe('models:read')
    expect(eventScope('changed', 'people')).toBe('people:read')
    expect(eventScope('changed', 'accounts')).toBe('today:read')
    expect(eventScope('changed', 'vaults')).toBeNull()
  })

  it('shows the install button as in progress only for the plugin being installed', () => {
    const entry = (id: string, available: boolean) => ({ key: id, id, name: id, description: '', category: 'other', catalog: { available } }) as unknown as Entry
    expect(installState(entry('hello', true), null)).toBe('ready')
    expect(installState(entry('hello', true), 'hello')).toBe('installing')
    expect(installState(entry('hello', true), 'daily_article')).toBe('ready')
    expect(installState(entry('hello', false), null)).toBe('unavailable')
    expect(installState({ key: 'local', id: 'local', from: null, name: 'local', description: '', category: 'other' }, null)).toBe('unavailable')
  })

  it('merges catalog and installed plugins', () => {
    const entries = mergeEntries(
      [
        { id: 'hello', name: 'Hello', installed: true, category: 'other', version: '0.1.0' },
      ],
      {
        items: [
          { id: 'hello', name: 'Hello', description: 'd', category: 'common', publisher: null, channel: 'stable', latest: '0.1.1', size: 1, available: true, platforms: [], installed: '0.1.0' },
          { id: 'daily_article', name: 'Daily', description: 'd', category: 'leisure', publisher: null, channel: 'stable', latest: '0.1.1', size: 1, available: true, platforms: [], installed: null },
        ],
        delisted: [],
        registry: { repo: 'r' },
      },
    )
    expect(entries.map((e) => [e.id, e.category, !!e.installed, !!e.catalog])).toEqual([
      ['hello', 'common', true, true],
      ['daily_article', 'leisure', false, true],
    ])
  })

  it('finds plugins by every word, whatever the spacing, and by the category as it is shown', () => {
    const e = (id: string, name: string, description: string, category = 'common') => ({ key: id, id, from: null, name, description, category }) as Entry
    const all = [e('stock', '재고 관리', '들어오고 나간 것을 적어요'), e('buying', '구매 관리', '모자란 재고를 찾아 발주해요'), e('budget', '가계부', '쓴 돈을 적어요', 'money')]
    const names: Record<string, string> = { common: '공통', money: '돈 관리' }
    const shown = (x: Entry) => names[categoryOf(x)] ?? ''
    const ids = (q: string) => all.filter((x) => matchEntry(x, q, shown(x))).map((x) => x.id)
    expect(ids('재고관리')).toEqual(['stock'])
    expect(ids('재고 발주')).toEqual(['buying'])
    expect(ids('돈관리')).toEqual(['budget'])
    expect(ids('  ')).toHaveLength(3)
    expect(byName([all[1]!, all[0]!], '재고').map((x) => x.id)).toEqual(['stock', 'buying'])
    expect(nearEntries(all, '자동차 재고 발주', shown, 4).map((x) => x.id)).toEqual(['buying', 'stock'])
    expect(nearEntries(all, '수의사 예약', shown, 4)).toEqual([])
  })

  it('narrows by domain, app and whether it is installed', () => {
    const e = (id: string, category: string, apps: string[], installed = false) => ({ key: id, id, from: null, name: id, description: '', category, catalog: { apps }, installed: installed ? {} : undefined }) as unknown as Entry
    const all = [e('budget', 'money', ['tting-os']), e('stock', 'common', ['tting-os', 'tting-task-manager'], true), e('odd', 'productivity', ['tting-task-manager'])]
    const ids = (f: Partial<typeof NO_FILTER>) => filterEntries(all, { ...NO_FILTER, ...f }, () => '').map((x) => x.id)
    expect(ids({})).toEqual(['budget', 'stock', 'odd'])
    expect(ids({ domain: 'business' })).toEqual(['stock'])
    expect(ids({ app: 'tting-os' })).toEqual(['budget', 'stock'])
    expect(ids({ state: 'new', app: 'tting-task-manager' })).toEqual(['odd'])
    expect(ids({ state: 'installed' })).toEqual(['stock'])
  })

  it('starts the list with one plugin of each category', () => {
    const e = (id: string, category: string): Entry => ({ key: id, id, from: null, name: id, description: '', category })
    expect(mixed(shelvesOf([e('a', 'money'), e('b', 'money'), e('c', 'common'), e('d', 'money')])).map((x) => x.id)).toEqual(['a', 'c', 'b', 'd'])
    expect(mixed([])).toEqual([])
    expect(shelvesOf([e('old', 'productivity'), e('shop', 'store'), e('budget', 'money')]).map((s) => [s.domain, s.category])).toEqual([
      ['personal', 'money'],
      ['business', 'store'],
      [null, 'other'],
    ])
  })

  it('colors a plugin by its own tile, and by its category when it has none', () => {
    const e = (tile: string | null, app?: string) => ({ key: 'x', id: 'x', from: null, name: 'x', description: '', category: 'money', catalog: { tile }, installed: app && { tile: app } }) as unknown as Entry
    expect(tileNameOf(e('rose'))).toBe('rose')
    expect(tileNameOf(e(null, 'teal'))).toBe('teal')
    expect(tileNameOf(e(null, 'slate'))).toBe('green')
    expect(tileNameOf(e(null))).toBe('green')
  })

  it('keeps the categories in step with the server and names each one', () => {
    const rust = readFileSync(new URL('../../../../../modules/plugins/src/manifest.rs', import.meta.url), 'utf8')
    const list = rust.slice(rust.indexOf('const CATEGORIES')).match(/= \[([^\]]*)\]/)![1]!
    expect([...list.matchAll(/"([a-z_]+)"/g)].map((m) => m[1])).toEqual(Object.values(CATEGORIES).flat())
    const en = JSON.parse(readFileSync(new URL('../../../../../../locales/en/plugins.json', import.meta.url), 'utf8')) as Record<string, string>
    for (const c of [...Object.values(CATEGORIES).flat(), 'other']) expect(en[`category.${c}`], c).toBeTruthy()
  })

  it('keeps plugins with the same id from different places apart', () => {
    const item = (name: string, repo?: string) => ({ id: 'news', from: repo ? { repo } : null, name, description: '', category: 'other', publisher: null, channel: 'stable', latest: '1.0.0', size: 1, available: true, platforms: [], installed: null })
    const catalog = { items: [item('Official'), item('Ours', 'acme/tools'), item('Theirs', 'other/tools')], delisted: [], registry: { repo: 'tting/plugins' } }
    const rows = (from?: PluginFrom | null) =>
      mergeEntries(from === undefined ? [] : [{ id: 'news', name: 'Mine', installed: true, from }], catalog).map((e) => [e.key, placeOf(e.from), !!e.installed, !!e.catalog])
    expect(rows()).toEqual([
      ['news', null, false, true],
      ['news@acme/tools', 'acme/tools', false, true],
      ['news@other/tools', 'other/tools', false, true],
    ])
    expect(rows({ repo: 'Acme/tools' })).toEqual([
      ['news@tting/plugins', null, false, true],
      ['news', 'Acme/tools', true, true],
      ['news@other/tools', 'other/tools', false, true],
    ])
    expect(rows({ file: 'news.zip' })).toEqual([
      ['news@tting/plugins', null, false, true],
      ['news@acme/tools', 'acme/tools', false, true],
      ['news@other/tools', 'other/tools', false, true],
      ['news', 'news.zip', true, false],
    ])
  })

  it('keeps the scope table in step with the server', () => {
    const rust = readFileSync(new URL('../../../../../modules/plugins/src/access.rs', import.meta.url), 'utf8')
    const table = rust.slice(rust.indexOf('const SCOPES'), rust.indexOf('/// 사람이 눌러야 하는 동작'))
    const server: Record<string, string[]> = {}
    for (const m of table.matchAll(/\(\s*"([a-z]+:[a-z]+)",\s*&\[([^\]]*)\]/g)) server[m[1]!] = [...m[2]!.matchAll(/"([a-z_.]+)"/g)].map((x) => x[1]!)
    expect(server).toEqual(SCOPE_METHODS)
    const actions = rust.slice(rust.indexOf('pub const ACTIONS'), rust.indexOf('/// 설치만으로는'))
    expect([...actions.matchAll(/"([a-z_.]+)"/g)].map((x) => x[1])).toEqual(ACTION_SCOPES)
    const en = JSON.parse(readFileSync(new URL('../../../../../../locales/en/plugins.json', import.meta.url), 'utf8')) as Record<string, string>
    for (const scope of [...Object.keys(SCOPE_METHODS), ...ACTION_SCOPES]) expect(en[`scope.${scope.replace(/[:.]/g, '_')}`], scope).toBeTruthy()
  })

  it('opens every RPC the built-in window screens call', () => {
    const src = (rel: string) => new URL(`../../${rel}`, import.meta.url)
    const api = readFileSync(src('api.ts'), 'utf8')
    const methods = new Set([...api.matchAll(/^\s+'([a-z_]+\.[a-z_]+)': \[/gm)].map((m) => m[1]!))
    const seen = new Set<string>()
    const used = new Set<string>()
    let away = false
    const walk = (file: URL) => {
      if (seen.has(file.href)) return
      seen.add(file.href)
      const text = readFileSync(file, 'utf8')
      away ||= /<OnComputer[ .]/.test(text)
      for (const m of text.matchAll(/'([a-z_]+\.[a-z_]+)'/g)) if (methods.has(m[1]!)) used.add(m[1]!)
      for (const m of text.matchAll(/(?:from |import\()'(\.[^']+)'/g)) {
        const next = [`${m[1]}.ts`, `${m[1]}.tsx`].map((x) => new URL(x, file)).find((u) => existsSync(u))
        if (next && !/\/(api|i18n|api-types)\.ts$/.test(next.pathname)) walk(next)
      }
    }
    walk(src('plugins/window/screens.ts'))
    walk(src('plugins/window/WindowView.tsx'))
    const open = openMethods(WINDOW.permissions.app)
    // `remote.call` 은 `OnComputer` 아래에서만 나간다. 창에는 그 자리가 없어 권한도 주지 않는다
    expect([away, open.has('remote.call')]).toEqual([false, false])
    expect([...used].filter((m) => !open.has(m) && m !== 'remote.call')).toEqual([])
    expect(used.has('app.today')).toBe(true)
    expect(open.has('settings.get')).toBe(false)
  })
})
