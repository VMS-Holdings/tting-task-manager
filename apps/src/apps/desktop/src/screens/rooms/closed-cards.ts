// 할 일 방에서 닫은 카드(「이 할 일을 끝낼까요?」 · 「Run 이 멈췄어요」). 카드만 감춘다: 할 일과 Run 은 그대로다.
// 일어난 때까지 이름에 넣어, 새 결과나 새 오류가 나면 새 카드로 다시 보인다.
import type { Item, Run } from '../../api-types'
import { storedList } from '../../parts/stored-list'

const closed = storedList('tting-task-manager.closed-cards')

export const closeCard = (name: string) => closed.put(name, true)
export const useCardClosed = closed.useHas

export function finishCard(item: Pick<Item, 'ref' | 'meta'>): string {
  const ask = item.meta.finish_ask as { at?: unknown } | null | undefined
  return `finish:${item.ref}@${typeof ask?.at === 'string' ? ask.at : ''}`
}

export const stoppedCard = (run: Pick<Run, 'id' | 'finished_at'>): string => `stopped:${run.id}@${run.finished_at ?? ''}`
