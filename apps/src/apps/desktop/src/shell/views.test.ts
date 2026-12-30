import { describe, expect, it, vi } from 'vitest'
import { back, forward, go, peekRoute, type ScreenId } from './nav'
import { forgetChat, goPlace, goView, movePlugin, PLACES, pluginRoute, remember, SIDE_EXPLORER, SIDE_EXTENSIONS, sideRoute, viewOf, VIEWS, viewsOn } from './views'

const stubWindow = () => vi.stubGlobal('window', { location: { hash: '' }, history: { state: null, replaceState: () => {} } })

describe('heading 탭', () => {
  it('탭은 할 일 · 대화 · Explorer 셋이고 오늘은 탭이 아니다', () => {
    expect(VIEWS.map((v) => v.id)).toEqual(['tasks', 'chatting', 'explorer'])
  })
  it('숫자 키 1–4 는 오늘 · 할 일 · 대화 · Explorer 그대로다', () => {
    expect(PLACES.map((p) => [p.id, p.key])).toEqual([
      ['today', '1'],
      ['tasks', '2'],
      ['chatting', '3'],
      ['explorer', '4'],
    ])
  })
  it('탭은 자기 화면에서만 골라진다', () => {
    expect(viewOf('tasks')).toBe('tasks')
    expect(viewOf('rooms')).toBe('chatting')
    expect(viewOf('explorer')).toBe('explorer')
  })
  it('탭은 할 일의 세 화면에서만 보이고 다른 메뉴에는 없다', () => {
    for (const s of ['tasks', 'rooms', 'explorer'] as const) expect(viewsOn(s).map((v) => v.id), s).toEqual(['tasks', 'chatting', 'explorer'])
    const none: ScreenId[] = ['today', 'chats', 'note', 'mail', 'people', 'trigger', 'graph', 'computers', 'plugins', 'market', 'plugin', 'settings', 'help']
    for (const s of none) expect([viewOf(s), viewsOn(s)], s).toEqual([null, []])
  })
  it('사이드바 묶음: Explorer 는 할 일부터 내 컴퓨터까지(일반 대화는 할 일 바로 아래), Extensions 는 플러그인', () => {
    expect(SIDE_EXPLORER).toEqual(['tasks', 'chats', 'note', 'mail', 'people', 'trigger', 'graph', 'computers'])
    expect(SIDE_EXTENSIONS).toEqual(['plugins'])
  })
  it('사이드바의 일반 대화는 고른 대화를 다시 열고, 그 대화가 할 일 방으로 옮겨 갔으면 목록을 연다', () => {
    expect(sideRoute('chats')).toEqual({ screen: 'chats' })
    remember({ screen: 'chats', session: 'S1' })
    remember({ screen: 'note' })
    expect(sideRoute('chats')).toEqual({ screen: 'chats', session: 'S1' })
    expect(sideRoute('note')).toEqual({ screen: 'note' })
    forgetChat()
    expect(sideRoute('chats')).toEqual({ screen: 'chats' })
  })
  it('고른 일반 대화는 다시 켜도 기억한다: 저장소에 남기고, 잊으면 지운다', () => {
    const store = new Map<string, string>()
    vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) })
    remember({ screen: 'chats', session: 'S7' })
    expect(store.get('tting-task-manager.last-chat')).toBe('S7')
    remember({ screen: 'chats', session: 'S7' })
    expect([...store.entries()]).toEqual([['tting-task-manager.last-chat', 'S7']])
    remember({ screen: 'chats' })
    expect(store.has('tting-task-manager.last-chat')).toBe(false)
    remember({ screen: 'chats', session: 'S8' })
    forgetChat()
    expect(store.has('tting-task-manager.last-chat')).toBe(false)
    vi.unstubAllGlobals()
  })
  it('Explorer 탭은 늘 폴더 화면을 연다: 다른 화면에서는 보던 폴더, 폴더 화면에서는 맨 위', () => {
    stubWindow()
    goView('explorer', 'note')
    expect(peekRoute()).toEqual({ screen: 'explorer' })
    remember({ screen: 'explorer', key: 'F1' })
    remember({ screen: 'note' })
    remember({ screen: 'mail' })
    goView('explorer', 'mail')
    expect(peekRoute()).toEqual({ screen: 'explorer', key: 'F1' })
    goView('explorer', 'explorer')
    expect(peekRoute()).toEqual({ screen: 'explorer' })
    vi.unstubAllGlobals()
  })
  it('숫자 키 자리로 가기: 오늘은 오늘 화면, 대화는 고른 방', () => {
    stubWindow()
    remember({ screen: 'rooms', task: '#T1' })
    goPlace('chatting', 'today')
    expect(peekRoute()).toEqual({ screen: 'rooms', task: '#T1' })
    goPlace('today', 'rooms')
    expect(peekRoute()).toEqual({ screen: 'today' })
    goPlace('tasks', 'today')
    expect(peekRoute()).toEqual({ screen: 'tasks' })
    vi.unstubAllGlobals()
  })
})

describe('플러그인 안의 자리', () => {
  const shop = (at?: string) => ({ screen: 'plugin' as const, key: 'shop', ...(at ? { at } : {}) })
  /** 셸처럼 연 화면을 기억한다 */
  const open = (r: Parameters<typeof go>[0]) => (go(r), remember(peekRoute()))
  it('목록 → 상세 → 뒤로는 목록, 앞으로는 상세', () => {
    stubWindow()
    open({ screen: 'today' })
    open(shop())
    expect(movePlugin('shop', 'order/12', 'push')).toBe(true)
    expect(peekRoute()).toEqual(shop('order/12'))
    back()
    expect(peekRoute()).toEqual(shop())
    forward()
    expect(peekRoute()).toEqual(shop('order/12'))
    vi.unstubAllGlobals()
  })
  it('플러그인 안의 뒤로 단추는 앱의 뒤로와 같다: 앞 자리가 목록이면 기록을 되감고, 아니면 목록으로 새로 간다', () => {
    stubWindow()
    open({ screen: 'today' })
    open(shop())
    movePlugin('shop', 'order/12', 'push')
    movePlugin('shop', '', 'back')
    expect(peekRoute()).toEqual(shop())
    back()
    expect(peekRoute()).toEqual({ screen: 'today' })
    open(shop('order/12'))
    movePlugin('shop', '', 'back')
    expect(peekRoute()).toEqual(shop())
    back()
    expect(peekRoute()).toEqual(shop('order/12'))
    vi.unstubAllGlobals()
  })
  it('자리만 바꾸거나 같은 자리를 다시 알리면 기록이 늘지 않는다', () => {
    stubWindow()
    open({ screen: 'today' })
    open(shop())
    expect(movePlugin('shop', 'list?month=2026-12', 'replace')).toBe(true)
    expect(movePlugin('shop', 'list?month=2026-12', 'push')).toBe(false)
    back()
    expect(peekRoute()).toEqual({ screen: 'today' })
    vi.unstubAllGlobals()
  })
  it('안 보이는 동안 옮긴 자리는 앱을 옮기지 않고, 메뉴를 누르면 그 자리로 간다. 그 플러그인에서 다시 누르면 첫 화면', () => {
    stubWindow()
    open(shop())
    movePlugin('shop', 'order/12', 'push')
    remember(peekRoute())
    open({ screen: 'today' })
    expect(pluginRoute('shop', peekRoute())).toEqual(shop('order/12'))
    expect(movePlugin('shop', 'order/13', 'push')).toBe(false)
    expect(peekRoute()).toEqual({ screen: 'today' })
    open(pluginRoute('shop', peekRoute()))
    expect(peekRoute()).toEqual(shop('order/13'))
    expect(pluginRoute('shop', peekRoute())).toEqual(shop())
    expect(pluginRoute('other', peekRoute())).toEqual({ screen: 'plugin', key: 'other' })
    vi.unstubAllGlobals()
  })
})
