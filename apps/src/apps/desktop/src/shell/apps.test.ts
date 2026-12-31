import { describe, expect, it } from 'vitest'
import { appOf, isScreen, OPTIONAL, sideApps, turnedOff } from './apps'
import { VIEWS } from './views'

describe('앱 등록소', () => {
  it('사이드바는 등록소의 순서를 따른다', () => {
    expect(sideApps('top')).toEqual(['today'])
    expect(sideApps('explorer')).toEqual(['tasks', 'chats', 'note', 'mail', 'people', 'trigger', 'graph', 'computers'])
    expect(sideApps('extensions')).toEqual(['plugins'])
    expect(sideApps('bottom')).toEqual(['help', 'settings'])
  })
  it('오늘 · 할 일의 세 보기 · 일반 대화 · 플러그인 · 설정은 끌 수 없다', () => {
    expect(OPTIONAL).toEqual(['note', 'mail', 'people', 'trigger', 'graph', 'computers'])
    for (const v of VIEWS.flatMap((x) => x.on)) expect(OPTIONAL).not.toContain(v)
  })
  it('손으로 적은 모르는 화면이나 끌 수 없는 화면은 무시한다', () => {
    expect(turnedOff(['people', 'tasks', 'nope', 'settings'])).toEqual(['people'])
    expect(turnedOff(undefined)).toEqual([])
  })
  it('화면 이름을 등록소로 가린다', () => {
    expect(isScreen('mail')).toBe(true)
    expect(isScreen('desk')).toBe(false)
    expect(appOf('explorer').label).toBe('shell.view_explorer')
  })
})
