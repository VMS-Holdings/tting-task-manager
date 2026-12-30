// @vitest-environment jsdom
// 플러그인의 요청이 비서가 눌러서 나온 것인지 가리는 일. 화면에서 이어지는 것은 e2e/assistant-screen.spec.ts 가 본다.
import { afterEach, expect, it, vi } from 'vitest'
import { Pane } from './screen-pane'

const given = vi.hoisted(() => [] as MessagePort[])
vi.mock('../parts/post-message', async (real) => ({
  ...(await real<typeof import('../parts/post-message')>()),
  postTo: (_to: unknown, _m: unknown, _self: unknown, [port]: MessagePort[]) => void given.push(port!),
}))

afterEach(() => vi.useRealTimers())

/** 비서가 누른다. 칸이 받은 포트를 준다 */
function press(pane: Pane, label: string): MessagePort {
  pane.drive(label)
  void pane.ask({ op: 'act', ref: 'a1', action: 'press' }, 60_000)
  return given.at(-1)!
}
function pressed(): { pane: Pane; port: MessagePort } {
  const pane = new Pane('a', () => ({ contentWindow: {} }) as HTMLIFrameElement)
  return { pane, port: press(pane, '보내기') }
}
const echo = (port: MessagePort, before?: () => void) => {
  port.onmessage = (e) => (before?.(), port.postMessage(e.data))
}

it('a request is the assistant’s until the person touches the plugin', async () => {
  const { pane, port } = pressed()
  echo(port)
  expect(await pane.driver()).toBe('보내기')
})

it('news that the person touched it first counts, even when the request got here before it', async () => {
  const { pane, port } = pressed()
  const at = Date.now()
  echo(port, () => port.postMessage({ kind: 'human', at }))
  expect(await pane.driver()).toBeNull()
  expect(pane.driven).toBeNull()
})

it('a touch after the request does not let that request through', async () => {
  const { pane, port } = pressed()
  echo(port, () => port.postMessage({ kind: 'human', at: Date.now() + 5 }))
  expect(await pane.driver()).toBe('보내기')
  expect(pane.driven).toBeNull()
})

it('late news about the press before does not count for this one', async () => {
  const { pane, port } = pressed()
  const now = press(pane, '지우기')
  port.postMessage({ kind: 'human', at: Date.now() })
  echo(now)
  await new Promise((r) => setTimeout(r, 20))
  expect(await pane.driver()).toBe('지우기')
})

it('a plugin that does not answer is asked about', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  const { pane } = pressed()
  const got = pane.driver()
  await vi.advanceTimersByTimeAsync(1_000)
  expect(await got).toBe('보내기')
})
