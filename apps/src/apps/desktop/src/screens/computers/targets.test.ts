import { describe, expect, it } from 'vitest'
import type { LiveTask, Session, TurnItem } from '../../api-types'
import { computerRoute } from '../../shell/nav'
import { liveAt, roomAt, turnAt, working } from './targets'

const turn = (route: string | null) => ({ kind: 'result', subject: 's', route }) as unknown as TurnItem

describe('다른 컴퓨터에서 고른 줄이 여는 자리', () => {
  it('대화는 할 일에 붙었으면 그 할 일로, 아니면 대화로 연다', () => {
    expect(roomAt({ id: 'S1', task_ref: 'I1' } as Session)).toEqual({ task: 'I1' })
    expect(roomAt({ id: 'S1', task_ref: null } as Session)).toEqual({ session: 'S1' })
  })
  it('진행 중인 것은 할 일의 Run 이나 대화로 열고, 둘 다 없으면 열지 않는다', () => {
    expect(liveAt({ ref: 'I1', run: 'R1' } as LiveTask)).toEqual({ task: 'I1', run: 'R1' })
    expect(liveAt({ ref: null, run: null, session: 'S1' } as unknown as LiveTask)).toEqual({ session: 'S1' })
    expect(liveAt({ ref: null, run: null, session: null } as unknown as LiveTask)).toBeNull()
  })
  it('여는 자리가 없는 내 차례는 누를 수 없다', () => {
    expect(turnAt(turn(null))).toBeNull()
  })
  it('내 차례를 기다리는 것은 진행 중에 또 나오지 않는다', () => {
    expect(working([{ kind: 'working', run: 'A' }, { kind: 'approval', run: 'B' }] as LiveTask[]).map((l) => l.run)).toEqual(['A'])
  })
  it('주소는 컴퓨터와 고른 것을 함께 담는다', () => {
    expect(computerRoute('C1', { task: 'I1', run: 'R1' })).toMatchObject({ screen: 'computers', key: 'C1', task: 'I1', run: 'R1' })
  })
})
