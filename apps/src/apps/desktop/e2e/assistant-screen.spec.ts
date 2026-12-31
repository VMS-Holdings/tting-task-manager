// AI 비서가 플러그인 화면을 읽고 대신 누르는 길: 서버의 `screen_ask` → 셸 → 칸 안의 `__sdk/screen.js` → `assistant.screen_answer`
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const SCREEN_JS = readFileSync(fileURLToPath(new URL('../src/parts/read-screen.js', import.meta.url)), 'utf8')

interface View {
  text: string
  title?: string
  label?: string
  asked?: 'allowed' | 'refused' | null
}
type Answer = { id: string; value?: View; error?: string }
type Fake = { calls: { method: string; args: Record<string, unknown> }[]; emit: (e: unknown) => void }
const fake = <R,>(page: Page, f: (x: Fake) => R) => page.evaluate(`(${f.toString()})(window.fake)`) as Promise<R>

/** 주문 하나를 보내는 화면. 보내기만 사람의 승인을 받는다고 선언했다 (`asks`) */
const SHOP = `<!doctype html><html><head><script type="module" src="/__sdk/screen.js"></script></head><body>
  <h1>Orders</h1>
  <label>Memo <input id="memo"></label>
  <button id="save">Save memo</button>
  <button id="send">Send order</button>
  <button id="close">Close day</button>
  <p id="out">idle</p>
  <div data-tting-private>card 1234</div>
  <script>
    let seq = 0
    const out = document.getElementById('out')
    const call = (method, args) => {
      out.textContent = 'asking'
      parent.postMessage({ kind: 'call', seq: String(++seq), method, args }, '*')
    }
    addEventListener('message', (e) => {
      if (e.data?.kind === 'event') out.textContent = 'read again'
      if (e.data?.kind === 'confirm_result' && e.data.ok) call('orders.send', {})
    })
    addEventListener('message', (e) => { if (e.data?.kind === 'result') out.textContent = e.data.ok ? 'done ' + e.data.value.ran : 'failed ' + e.data.error.code })
    document.getElementById('save').onclick = () => call('orders.save', { memo: document.getElementById('memo').value })
    document.getElementById('send').onclick = () => call('orders.send', {})
    document.getElementById('close').onclick = () => parent.postMessage({ kind: 'confirm', seq: 'c1', title: 'Close the day?', confirm: 'Close' }, '*')
  </script></body></html>`

async function boot(page: Page, hash: string) {
  await page.route('http://tting-task-manager-plugin.shop.localhost/**', (r) =>
    r.request().url().includes('/__sdk/screen.js') ? r.fulfill({ contentType: 'text/javascript', body: SCREEN_JS }) : r.fulfill({ contentType: 'text/html', body: SHOP }),
  )
  await page.addInitScript(() => {
    if (window !== window.top) return
    const callbacks: Record<number, (e: unknown) => void> = {}
    const heard: Record<string, number> = {}
    let next = 1
    const calls: { method: string; args: Record<string, unknown> }[] = []
    const info = { id: 'shop', name: 'Shop', entry: 'index.html', version: '0.1.0', dev: false, lang: 'en', dir: 'ltr', locale_messages: {}, header: 'app', asks: ['orders.send'] }
    const settings = { platform: 'windows-x64', telemetry: { usage: false }, screens: { off: [] }, assistant: { call: false } }
    const answer = (method: string, args: Record<string, unknown>) => {
      if (method === 'plugins.frame') return { ok: true, value: info }
      if (method === 'settings.get') return { ok: true, value: settings }
      if (method === 'plugins.call') return { ok: true, value: { ran: args.method } }
      if (method.startsWith('assistant.screen')) return { ok: true, value: {} }
      return { ok: false, error: { code: 'not_found', message: 'offline' } }
    }
    const invoke = async (cmd: string, a: { event: string; handler: number; method: string; args: Record<string, unknown> }) => {
      if (cmd === 'plugin:event|listen') return (heard[a.event] = a.handler)
      if (cmd === 'watchdog_state') return 'healthy'
      if (cmd !== 'tting_task_manager_call') return null
      calls.push({ method: a.method, args: a.args })
      return answer(a.method, a.args)
    }
    const emit = (payload: unknown) => callbacks[heard['tting-task-manager://event'] ?? -1]?.({ event: 'tting-task-manager://event', id: 1, payload })
    const metadata = { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } }
    const transformCallback = (f: (e: unknown) => void) => ((callbacks[next] = f), next++)
    Object.assign(window, {
      fake: { calls, emit, heard },
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
      __TAURI_INTERNALS__: { metadata, invoke, transformCallback, unregisterCallback: () => {} },
    })
  })
  await page.goto(`${APP}/${hash}`)
  await page.waitForFunction(() => 'tting-task-manager://event' in (window as unknown as { fake: { heard: object } }).fake.heard)
}

async function open(page: Page) {
  await boot(page, '#/plugin?key=shop')
  const frame = page.locator('[data-screen="plugin"]').frameLocator('iframe')
  await expect(frame.getByRole('heading', { name: 'Orders' })).toBeVisible()
  return frame
}

let count = 0
/** 서버 대신 묻는다. 답은 기다리지 않고 id 만 준다 */
async function ask(page: Page, args: Record<string, unknown>): Promise<string> {
  const id = `q${++count}`
  await page.evaluate(
    ([id, args]) => {
      const f = (window as unknown as { fake: Fake }).fake
      const client = f.calls.filter((c) => c.method === 'assistant.screen').at(-1)?.args.client
      f.emit({ kind: 'screen_ask', data: { id, client, ms: 60_000, max: 6_000, ...(args as object) } })
    },
    [id, args] as const,
  )
  return id
}
const answers = (page: Page) => fake(page, (f) => f.calls.filter((c) => c.method === 'assistant.screen_answer').map((c) => c.args as unknown as Answer))
async function answerOf(page: Page, id: string): Promise<Answer> {
  await expect.poll(async () => (await answers(page)).some((a) => a.id === id), { timeout: 15_000 }).toBe(true)
  return (await answers(page)).find((a) => a.id === id)!
}
const read = async (page: Page) => (await answerOf(page, await ask(page, { op: 'read' }))).value!
const ran = (page: Page) => fake(page, (f) => f.calls.filter((c) => c.method === 'plugins.call').map((c) => c.args.method))
const refOf = (text: string, name: string) => new RegExp(`"${name}" \\[([a-z]+\\d+)\\]`).exec(text)![1]!

test('the assistant reads the plugin on the screen, with a number on everything it can press', async ({ page }) => {
  await open(page)
  const seen = await read(page)
  expect(seen.text).toContain('# Orders')
  expect(seen.text).toMatch(/button "Send order" \[[a-z]+\d+\]/)
  expect(seen.text).toMatch(/textbox "Memo" \[[a-z]+\d+\]/)
  expect(seen.text).toContain('idle')
  expect(seen.text).not.toContain('1234')
  expect(seen.title).toBe('Shop')
})

test('it fills and presses, and what the plugin did not mark runs right away', async ({ page }) => {
  await open(page)
  const { text } = await read(page)
  const filled = await answerOf(page, await ask(page, { op: 'use', ref: refOf(text, 'Memo'), action: 'fill', value: 'two boxes' }))
  expect(filled.value!.text).toContain('= "two boxes"')
  const saved = await answerOf(page, await ask(page, { op: 'use', ref: refOf(text, 'Save memo'), action: 'press' }))
  expect(saved.value).toMatchObject({ label: 'Save memo', asked: null })
  expect(saved.value!.text).toContain('done orders.save')
  await expect(page.getByRole('alertdialog')).toHaveCount(0)
})

test('what the plugin marked waits for the person, and a press by the person does not', async ({ page }) => {
  const frame = await open(page)
  const { text } = await read(page)
  const send = refOf(text, 'Send order')
  const dialog = page.getByRole('alertdialog')

  const refused = await ask(page, { op: 'use', ref: send, action: 'press' })
  await expect(dialog).toContainText('Send order')
  await expect(dialog).toContainText('orders.send')
  expect(await ran(page)).toEqual([])
  await dialog.getByRole('button', { name: 'Cancel' }).click()
  const no = await answerOf(page, refused)
  expect(no.value).toMatchObject({ label: 'Send order', asked: 'refused' })
  expect(no.value!.text).toContain('failed')
  expect(await ran(page)).toEqual([])

  const allowed = await ask(page, { op: 'use', ref: send, action: 'press' })
  await dialog.getByRole('button', { name: 'Allow' }).click()
  const yes = await answerOf(page, allowed)
  expect(yes.value!.asked).toBe('allowed')
  expect(yes.value!.text).toContain('done orders.send')

  await frame.getByRole('button', { name: 'Send order' }).click()
  await expect.poll(() => ran(page)).toEqual(['orders.send', 'orders.send'])
  await expect(dialog).toHaveCount(0)
})

// 요청은 창으로, 사람이 만졌다는 소식은 비서의 포트로 간다. 바쁠 때는 소식이 요청보다 늦다
test('a press by the person is not asked about even when the news of it comes late', async ({ page }) => {
  const frame = await open(page)
  await frame.locator('body').evaluate(() => {
    const post = MessagePort.prototype.postMessage
    MessagePort.prototype.postMessage = function (this: MessagePort, m: unknown) {
      setTimeout(() => post.call(this, m), 100)
    }
  })
  const { text } = await read(page)
  const dialog = page.getByRole('alertdialog')
  const allowed = await ask(page, { op: 'use', ref: refOf(text, 'Send order'), action: 'press' })
  await dialog.getByRole('button', { name: 'Allow' }).click()
  expect((await answerOf(page, allowed)).value).toMatchObject({ asked: 'allowed' })

  await frame.getByRole('button', { name: 'Send order' }).click()
  await expect.poll(() => ran(page)).toEqual(['orders.send', 'orders.send'])
  await expect(dialog).toHaveCount(0)
})

test('a question the plugin asked itself is not asked again', async ({ page }) => {
  await open(page)
  const { text } = await read(page)
  const closed = await ask(page, { op: 'use', ref: refOf(text, 'Close day'), action: 'press' })
  const dialog = page.getByRole('alertdialog')
  await expect(dialog).toContainText('Close the day?')
  await dialog.getByRole('button', { name: 'Close' }).click()
  expect((await answerOf(page, closed)).value).toMatchObject({ asked: 'allowed' })
  await expect.poll(() => ran(page)).toEqual(['orders.send'])
  await expect(dialog).toHaveCount(0)
})

test('the plugin hears that its own tools changed its data, and nothing about other plugins', async ({ page }) => {
  const frame = await open(page)
  const changed = (scope: string) => page.evaluate((scope) => (window as unknown as { fake: Fake }).fake.emit({ kind: 'changed', data: { scope } }), scope)
  await changed('plugin:other')
  await changed('tasks')
  await page.waitForTimeout(200)
  await expect(frame.locator('#out')).toHaveText('idle')
  await changed('plugin:shop')
  await expect(frame.locator('#out')).toHaveText('read again')
})

test('a number that is gone is refused instead of pressing something else', async ({ page }) => {
  const frame = await open(page)
  const { text } = await read(page)
  const send = refOf(text, 'Send order')
  await frame.locator('#send').evaluate((el) => el.remove())
  expect((await answerOf(page, await ask(page, { op: 'use', ref: send, action: 'press' }))).error).toContain('read the screen again')
  expect((await answerOf(page, await ask(page, { op: 'use', ref: 'zz9', action: 'press' }))).error).toContain('read the screen again')
  expect(await ran(page)).toEqual([])
})

test('a window taken out of the app answers for what it shows', async ({ page }) => {
  await boot(page, '#/pop?task=%23T1&run=R1')
  await expect(page.getByTestId('pop-window')).toBeVisible()
  const places = await fake(page, (f) => f.calls.filter((c) => c.method === 'assistant.screen').map((c) => c.args.screen))
  expect(places.at(-1)).toMatchObject({ screen: 'rooms', task: '#T1', run: 'R1' })
  expect((await read(page)).title).toBe('rooms')
})
