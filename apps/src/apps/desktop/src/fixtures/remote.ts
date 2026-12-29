// 고정 자료: 같은 계정의 다른 컴퓨터. `?seed=computers` 에만 있고, 켜진 컴퓨터는 이 컴퓨터와 같은 자료로 답한다.
import { emitLocal, onServerEvent } from '../api'
import type { Computer } from '../api-types'
import { COMPUTERS, iso } from './data'
import { FixtureError, type Handlers } from './types'

const STUDIO = '0190b000-0000-7000-8000-000000000001'
const items: Computer[] = COMPUTERS
  ? [
      { id: STUDIO, name: 'Studio Mac', platform: 'macos', online: true, lastSeenAt: iso(0) },
      { id: '0190b000-0000-7000-8000-000000000002', name: 'Home PC', platform: 'windows', online: false, lastSeenAt: iso(300) },
    ]
  : []

/** 그 컴퓨터가 받는 명령 (`remote/src/allow.rs`) */
const ALLOWED = ['chat.rooms', 'chat.room', 'chat.messages', 'app.my_turn', 'runs.live', 'runs.list', 'app.tasks', 'app.item', 'terminal.approvals', 'buttons.list', 'agents.limits', 'process.load', 'chat.create', 'chat.send', 'chat.approve', 'chat.stop', 'app.capture', 'runs.reply', 'runs.accept', 'runs.discard', 'runs.stop', 'terminal.answer', 'buttons.press']

let following = false
function follow(): void {
  if (following) return
  following = true
  const send = (type: string, session: string | null, data: Record<string, unknown>) =>
    emitLocal({ kind: 'remote_event', data: { computer: STUDIO, id: null, type, session, data, at: iso(0) } as never })
  onServerEvent((e) => {
    if (e.kind === 'changed') send('changed', null, e.data)
    else if (e.kind === 'chat') {
      const { type, sessionId, ...data } = e.data
      send(type, sessionId, data)
    }
  })
}

const state = (key: string) => new FixtureError('conflict', key, `server.error.${key}`)

export default {
  'remote.computers': () => ({ items }),
  'remote.follow': () => {
    follow()
    return { ok: true, seconds: 120 }
  },
  'remote.call': async ({ computer, method, params }) => {
    const to = items.find((c) => c.id === computer)
    if (!to) throw new FixtureError('not_found', computer, 'server.error.remote_not_found')
    if (!to.online) throw state('remote_offline')
    if (method === 'remote.watch') return { ok: true, seconds: 120 }
    if (!ALLOWED.includes(method)) throw state('remote_old')
    const { fixtureTransport } = await import('./index')
    const r = await fixtureTransport.call(method, params)
    if (!r.ok) throw new FixtureError(r.error.code, r.error.message, r.error.key, r.error.vars)
    return r.value
  },
} satisfies Handlers
