// 답하는 중이라는 줄에 보일 것: 지금 단계와 이번 답에서 밟은 단계 수
import type { Approval, Message } from '../../api-types'
import { type Step, stepOf } from './steps'

export type Progress = { steps: number } & ({ stage: 'approval' | 'writing' | 'thinking' } | { stage: 'tool'; tool: Step })

export function progressOf({ messages, since, live, approvals }: { messages: Message[]; since: number | null; live: string; approvals: Approval[] }): Progress {
  const mine = messages.filter((m) => m.role === 'tool' && since !== null && Date.parse(m.at) >= since).map(stepOf).filter((s) => !s.parent)
  const steps = mine.length
  if (approvals.length) return { stage: 'approval', steps }
  const tool = mine.findLast((s) => !s.done && s.background === null)
  if (tool) return { stage: 'tool', tool, steps }
  return { stage: live ? 'writing' : 'thinking', steps }
}

const two = (n: number) => String(n).padStart(2, '0')

/** 지난 시간: `0:07` · `12:30` · `1:02:03` */
export function clock(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000))
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60]
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`
}
