// 다른 컴퓨터의 목록에서 고른 줄이 여는 자리 (화면 없이 시험한다)
import type { LiveTask, Session, TurnItem } from '../../api-types'
import { fromTarget, type Route } from '../../shell/nav'

export type At = Pick<Route, 'task' | 'run' | 'session'>

/** 여기서 열 수 있는 것은 할 일과 대화뿐이다. 메일 초안 · 다시 로그인처럼 그 컴퓨터에서 할 일이면 null */
export function turnAt(i: TurnItem): At | null {
  const r = fromTarget(i.route)
  if (r?.screen === 'rooms' && r.task) return { task: r.task, run: r.run }
  if (r?.screen === 'chats' && r.session) return { session: r.session }
  return null
}

export const liveAt = (l: LiveTask): At | null => (l.ref ? { task: l.ref, run: l.run ?? undefined } : l.session ? { session: l.session } : null)

export const roomAt = (s: Session): At => (s.task_ref ? { task: s.task_ref } : { session: s.id })

/** 「내 차례」에 이미 있는 것은 「진행 중」에 또 두지 않는다 */
export const working = (items: LiveTask[]): LiveTask[] => items.filter((l) => l.kind === 'working')
