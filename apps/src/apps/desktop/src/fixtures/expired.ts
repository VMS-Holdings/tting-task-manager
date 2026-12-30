// `?seed=expired`: Claude Code 의 로그인이 만료돼 일반 대화 하나와 Run 하나가 멈춘 상태. 다시 로그인하면 둘 다 이어 간다 (서버의 `agents.signed_in` 과 같다).
import type { Run } from '../api-types'
import { emitLocal } from '../api'
import { MESSAGES, push, simulateReply } from './chat-data'
import { changed } from './changed'
import { EXPIRED, RUNS, session, SESSIONS } from './data'

const SAID = 'Failed to authenticate: OAuth session expired and could not be refreshed'
const CHAT = 'S3801'
const RUN_CHAT = 'S3802'
const RESUMED = { auto: 'resume' }

const stopped = (): Run => RUNS.find((r) => r.id === 'R4004')!

if (EXPIRED) {
  SESSIONS.unshift(session(CHAT, 'app', null, 'Weekly ad spend summary', 'claude-opus-5-5', 1, 5), session(RUN_CHAT, 'run', 'T1006', 'Run — pixel double fire', 'claude-opus-5-5', 1, 50))
  push(CHAT, 'user', 'Summarize last week’s ad spend.', {}, 9)
  push(CHAT, 'assistant', SAID, { is_error: true, sign_in: 'claude' }, 9)
  push(CHAT, 'user', 'Try again, and split it by campaign.', {}, 5)
  push(CHAT, 'assistant', SAID, { is_error: true, sign_in: 'claude' }, 5)
  push(RUN_CHAT, 'user', 'Find and fix the cause of the duplicate pixel fire.', {}, 52)
  push(RUN_CHAT, 'assistant', SAID, { is_error: true, sign_in: 'claude' }, 50)
  Object.assign(stopped(), { session_id: RUN_CHAT, last_error: SAID, sign_in: 'claude' })
}

export function signedIn(): void {
  if (!EXPIRED || MESSAGES[CHAT]?.at(-1)?.meta.sign_in !== 'claude') return
  push(CHAT, 'user', '[Signed in again]', RESUMED)
  simulateReply(CHAT, 'Ad spend last week was **$12,480**, up 4% from the week before.')
  push(RUN_CHAT, 'user', '[Signed in again]', RESUMED)
  const r = stopped()
  Object.assign(r, { state: 'working', last_error: null, sign_in: null, finished_at: null, updated_at: new Date().toISOString() })
  emitLocal({ kind: 'run', data: { run: r.id, task: `#${r.task_id}`, state: 'working' } })
  changed('runs')
}
