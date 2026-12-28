import { describe, expect, it } from 'vitest'
import type { Approval, Message } from '../../api-types'
import { clock, progressOf } from './progress'

const SINCE = Date.parse('2026-12-28T01:00:00Z')
let seq = 0
const tool = (name: string, second: number, meta: Record<string, unknown> = {}): Message => ({
  session_id: 'S',
  seq: ++seq,
  role: 'tool',
  text: `${name}: ${name} it`,
  meta: { tool: { id: `t${seq}`, name, parent: null, done: true, ...meta } },
  at: new Date(SINCE + second * 1000).toISOString(),
})
const of = (messages: Message[], more: Partial<Parameters<typeof progressOf>[0]> = {}) => progressOf({ messages, since: SINCE, live: '', approvals: [], ...more })

describe('답하는 중이라는 줄', () => {
  it('지금 도는 도구를 보이고, 없으면 글을 쓰는지 생각하는지 보인다', () => {
    expect(of([])).toEqual({ stage: 'thinking', steps: 0 })
    expect(of([tool('Read', 1)], { live: 'The' })).toEqual({ stage: 'writing', steps: 1 })
    expect(of([tool('Read', 1), tool('Bash', 2, { done: false })], { live: 'The' })).toMatchObject({ stage: 'tool', tool: { name: 'Bash', summary: 'Bash it' }, steps: 2 })
  })
  it('지난 답의 단계와 서브에이전트의 단계는 세지 않는다', () => {
    expect(of([tool('Read', -5), tool('Agent', 1, { done: false }), tool('Grep', 2, { parent: 't', done: false })])).toMatchObject({ stage: 'tool', tool: { name: 'Agent' }, steps: 1 })
  })
  it('뒤에서 도는 명령은 지금 단계가 아니다', () => {
    expect(of([tool('Bash', 1, { done: false, background: true })])).toEqual({ stage: 'thinking', steps: 1 })
  })
  it('승인을 기다리면 도구보다 먼저 알린다', () => {
    expect(of([tool('Bash', 1, { done: false })], { approvals: [{ request_id: 'a' } as Approval] })).toEqual({ stage: 'approval', steps: 1 })
  })
  it('시작한 때를 모르면 단계를 세지 않는다', () => {
    expect(of([tool('Read', 1)], { since: null })).toEqual({ stage: 'thinking', steps: 0 })
  })
  it('지난 시간을 분 · 초로 적는다', () => {
    expect([-3000, 7400, 750_000, 3_723_000].map(clock)).toEqual(['0:00', '0:07', '12:30', '1:02:03'])
  })
})
