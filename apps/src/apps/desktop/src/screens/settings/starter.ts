// 「비서 세팅」의 줄과 켜 두는 예약 프롬프트의 처음 값. 켰는지는 서버가 실제 상태로 판정한다 (`app.starter`).
import type { BatchJob, Recur, StarterJob, StarterState, StarterStep } from '../../api-types'
import type { MsgKey } from '../../i18n'
import { toUtc } from '../trigger/time'

/** 보내기 전 확인 · 결제 전 멈춤은 끄는 것이 없다 */
const ALWAYS_ON = 2

export function starterProgress(s: StarterState): { done: number; total: number } {
  const steps = Object.values(s.steps)
  return { done: steps.filter(Boolean).length + ALWAYS_ON, total: steps.length + ALWAYS_ON }
}

export const STARTER_JOBS = ['brief', 'offers', 'saved', 'weekly'] as const satisfies readonly StarterJob[]

interface JobDefault {
  title: MsgKey
  prompt: MsgKey
  recur: () => Recur
  tools: BatchJob['tools']
  skip_empty: boolean
}

const EVERY_DAY = [0, 1, 2, 3, 4, 5, 6]
const SUNDAY = [0]
const at = (days: number[], hour: number): Recur => ({ kind: 'weekly', ...toUtc(days, hour * 60) })

export const JOB_DEFAULTS: Record<StarterJob, JobDefault> = {
  brief: { title: 'starter.brief', prompt: 'starter.brief_prompt', recur: () => at(EVERY_DAY, 8), tools: 'read', skip_empty: false },
  offers: { title: 'starter.offers', prompt: 'starter.offers_prompt', recur: () => ({ kind: 'every', minutes: 60 }), tools: 'none', skip_empty: true },
  saved: { title: 'starter.saved', prompt: 'starter.saved_prompt', recur: () => at(EVERY_DAY, 21), tools: 'read', skip_empty: true },
  weekly: { title: 'starter.weekly', prompt: 'starter.weekly_prompt', recur: () => at(SUNDAY, 21), tools: 'read', skip_empty: false },
}

/** 이것이 연결돼 있어야 뜻이 있는 줄 */
export const NEEDS: Partial<Record<StarterStep, 'calendar' | 'mail'>> = { events: 'calendar', offers: 'mail' }
