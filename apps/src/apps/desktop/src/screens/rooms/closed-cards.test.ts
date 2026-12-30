import { expect, it } from 'vitest'
import { finishCard, stoppedCard } from './closed-cards'

it('같은 결과 · 같은 오류의 카드는 이름이 같고, 새 결과나 새 오류가 나면 달라진다', () => {
  const task = (ref: string, at?: string) => finishCard({ ref, meta: { finish_ask: at ? { run: 'R1', at } : true } as never })
  expect(task('#T1', '2026-12-30T01:00:00Z')).toBe(task('#T1', '2026-12-30T01:00:00Z'))
  expect(task('#T1', '2026-12-30T02:00:00Z')).not.toBe(task('#T1', '2026-12-30T01:00:00Z'))
  expect(task('#T2', '2026-12-30T01:00:00Z')).not.toBe(task('#T1', '2026-12-30T01:00:00Z'))
  expect(task('#T1')).toBe(task('#T1'))

  const run = (id: string, finished_at: string | null) => stoppedCard({ id, finished_at })
  expect(run('R1', '2026-12-30T01:00:00Z')).toBe(run('R1', '2026-12-30T01:00:00Z'))
  expect(run('R1', '2026-12-30T02:00:00Z')).not.toBe(run('R1', '2026-12-30T01:00:00Z'))
  expect(run('R2', '2026-12-30T01:00:00Z')).not.toBe(run('R1', '2026-12-30T01:00:00Z'))
  expect(run('R1', null)).toBe(run('R1', null))
})
