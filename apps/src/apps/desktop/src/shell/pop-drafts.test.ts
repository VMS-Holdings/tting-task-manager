import { expect, it, vi } from 'vitest'

const said: { kind: string; ready: boolean }[] = []
let ready = false
let listening: () => void = () => {}

vi.mock('../api', async (real) => ({
  ...(await real<typeof import('../api')>()),
  inTauri: true,
  shell: vi.fn(),
  onShellEvent: () => new Promise<() => void>((r) => (listening = () => ((ready = true), r(() => {})))),
}))
vi.mock('@tauri-apps/api/event', () => ({ emit: (_: string, m: object) => said.push({ kind: 'ask' in m ? 'ask' : 'draft', ready }) }))

it('떼어 낸 창은 답을 들을 준비가 된 뒤에 쓰던 글을 묻는다', async () => {
  const { shareDrafts } = await import('./pop')
  const done = shareDrafts({ ask: 'run:R1' })
  await new Promise((r) => setTimeout(r, 20))
  expect(said).toEqual([])
  listening()
  await done
  await vi.waitFor(() => expect(said).toEqual([{ kind: 'ask', ready: true }]))
})
