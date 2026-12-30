// 할 일 대화를 숨긴 할 일들. 칸 크기처럼 이 컴퓨터에 기억한다. 숨기지 않은 것이 처음 모양이다.
import { storedList } from '../../parts/stored-list'

const hidden = storedList('tting-task-manager.task-chat-hidden')

export const hideChat = hidden.put
export const useChatHidden = hidden.useHas

/** 숨긴 대화가 알릴 것: 내 답을 기다리는 승인이 먼저고, 쓰는 중이면 아직 새 답이 아니다 */
export function chatNews(c: { approvals: number; busy: boolean; unread: boolean }): 'approval' | 'working' | 'answered' | null {
  return c.approvals ? 'approval' : c.busy ? 'working' : c.unread ? 'answered' : null
}
