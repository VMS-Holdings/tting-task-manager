import { describe, expect, it } from 'vitest'
import type { HubMcp, TtingConnector } from '../../api-types'
import { inClaude, inTting } from './elsewhere'

const mcp = (name: string, rest: Partial<HubMcp> = {}): HubMcp =>
  ({ provider: 'claude', name, display: null, target: null, scope: 'user', enabled: true, needs_login: false, status: 'connected', ...rest }) as HubMcp

describe('services already connected in Claude Code', () => {
  it('knows a server by its address or by its name', () => {
    const found = inClaude([
      mcp('claude_ai_Gmail', { display: 'claude.ai Gmail', scope: 'connector' }),
      mcp('work-chat', { target: 'mcp.slack.com' }),
      mcp('google-calendar'),
      mcp('playwright', { target: 'npx' }),
    ])
    expect([...found].sort()).toEqual(['google.calendar', 'google.mail', 'slack.messenger'])
  })

  it('counts a server that has not been checked yet, but not one that cannot be used in every chat', () => {
    expect([...inClaude([mcp('notion', { status: null })])]).toEqual(['notion'])
    const out: Partial<HubMcp>[] = [{ provider: 'agy' }, { scope: 'project' }, { scope: 'unknown' }, { enabled: false }, { status: 'unused' }, { status: 'failed' }, { status: 'needs_login' }, { needs_login: true, status: null }]
    for (const rest of out) expect(inClaude([mcp('notion', rest)]).size, JSON.stringify(rest)).toBe(0)
  })
})

it('a tting connector counts only while one of its connections works', () => {
  const link = (usable: boolean): TtingConnector['connections'][number] => ({ id: 'c', scope: 'personal', alias: 'me', usable, remedy: usable ? null : 'reconnect' })
  expect([...inTting([{ name: 'Notion', connections: [link(false), link(true)] }, { name: 'Google Calendar', connections: [link(false)] }, { name: 'Sentry', connections: [link(true)] }])]).toEqual(['notion'])
})
