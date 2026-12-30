// 연결 화면의 서비스가 앱 밖(Claude Code · tting 계정)에 이미 연결돼 있는지 가린다. 모르고 같은 서비스를 두 번 연결하지 않게 그 줄에 적는다.
import type { HubMcp, TtingConnector } from '../../api-types'
import { loaded, mcpTitle } from '../skills/model'
import type { Way } from './ConnectDialog'

/** 서비스마다 그 서비스의 MCP 주소와, 주소를 모를 때 보는 이름(소문자) */
const SERVICES: Record<string, { hosts: string[]; names: string[] }> = {
  notion: { hosts: ['mcp.notion.com'], names: ['notion'] },
  linear: { hosts: ['mcp.linear.app'], names: ['linear'] },
  atlassian: { hosts: ['mcp.atlassian.com'], names: ['atlassian', 'jira'] },
  trello: { hosts: ['mcp.trello.com'], names: ['trello'] },
  github: { hosts: ['api.githubcopilot.com'], names: ['github'] },
  'slack.messenger': { hosts: ['mcp.slack.com'], names: ['slack'] },
  figma: { hosts: ['mcp.figma.com'], names: ['figma'] },
  microsoft: { hosts: [], names: ['microsoft 365'] },
  'google.mail': { hosts: ['gmailmcp.googleapis.com'], names: ['gmail'] },
  'google.calendar': { hosts: ['calendarmcp.googleapis.com'], names: ['google calendar'] },
}

/** 화면의 한 줄을 가리키는 id. 도구가 아니면 한 제공자에 여럿일 수 있어 종류를 붙인다 */
export const serviceId = (w: Way): string => (w.setup.kind === 'tool' ? w.provider : `${w.provider}.${w.setup.kind}`)

function serviceOf(name: string, host: string | null): string | undefined {
  const plain = name
    .replace(/^claude\.ai /, '')
    .replace(/[-_]/g, ' ')
    .toLowerCase()
  return Object.keys(SERVICES).find((id) => SERVICES[id]!.hosts.includes(host ?? '') || SERVICES[id]!.names.includes(plain))
}

const found = (ids: (string | undefined)[]): ReadonlySet<string> => new Set(ids.filter((id) => id !== undefined))

const BROKEN: ReadonlySet<HubMcp['status']> = new Set(['needs_login', 'failed', 'not_configured'])
/** 대화가 어느 폴더에서 돌든 Claude Code 가 불러오는 서버만. 기록에만 남은 것과 한 프로젝트의 것은 뺀다 */
export const inClaude = (mcp: HubMcp[]): ReadonlySet<string> =>
  found(mcp.filter((m) => m.provider === 'claude' && m.scope !== 'unknown' && m.scope !== 'project' && loaded(m) && !m.needs_login && !BROKEN.has(m.status)).map((m) => serviceOf(mcpTitle(m), m.target)))

export const inTting = (connectors: TtingConnector[]): ReadonlySet<string> => found(connectors.filter((c) => c.connections.some((x) => x.usable)).map((c) => serviceOf(c.name, null)))
