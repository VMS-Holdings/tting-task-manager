import type { ChatEvent } from '../api-types'
import { useServerEvent } from '../shell/data'
import { chatOn, useOnComputer } from '../shell/on-computer'

/** 대화 하나의 흐름 이벤트(text · tool · done · error …)만 받는다 */
export function useChatEvents(session: string | null | undefined, handler: (c: ChatEvent) => void): void {
  const computer = useOnComputer()
  useServerEvent((e) => {
    const c = chatOn(computer, e)
    if (c && session && c.sessionId === session) handler(c)
  })
}
