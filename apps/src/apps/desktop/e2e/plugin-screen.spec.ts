// 바깥 플러그인 화면: 플러그인이 제목 줄을 스스로 그리는 자리와, 만든 파일을 다운로드 폴더에 저장하는 메시지
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const SAVED = '/Users/ana/Downloads/발주서 (2).xlsx'
type Fake = { calls: { method: string; args: unknown }[]; revealed: unknown[] }
type Frame = { got: { kind: string; seq?: string }[]; save: (seq: string, extra: object) => void }

const SHOP_PAGE = `<!doctype html><p>shop</p><script>
window.got = []
addEventListener('message', (e) => { window.got.push(e.data) })
window.save = (seq, extra) => { parent.postMessage({ kind: 'save_file', seq, ...extra }, '*'); return null }
</script>`

/** 데스크톱 메인 대신 답한다. 칸 주소는 Windows 모양(http)이라야 시험이 플러그인 문서를 대신 줄 수 있다 */
async function open(page: Page, header: 'app' | 'own', body = SHOP_PAGE, shows = 'shop', more = '') {
  await page.route(/^http:\/\/tting-task-manager-plugin\.(shop|desk)\.localhost\//, (r) =>
    r.fulfill({
      contentType: 'text/html',
      body,
    }),
  )
  await page.addInitScript(
    ({ header, saved }) => {
      if (window !== window.top) return
      const fake: Fake = { calls: [], revealed: [] }
      const names: Record<string, string> = { shop: 'Shop', desk: 'Desk' }
      const info = (id = 'shop') => ({ id, name: names[id], entry: 'index.html', version: '0.1.0', dev: false, lang: 'en', dir: 'ltr', locale_messages: {}, header })
      const settings = { platform: 'windows-x64', telemetry: { usage: false }, screens: { off: [] }, assistant: { call: false } }
      const answer = (method: string, args: { file?: string; id?: string }) => {
        if (method === 'plugins.frame') return { ok: true, value: info(args.id) }
        if (method === 'plugins.list') return { ok: true, value: { items: Object.entries(names).map(([id, name]) => ({ id, name, enabled: true, ui: 'index.html', menu: { label: name } })) } }
        if (method === 'settings.get') return { ok: true, value: settings }
        if (method === 'plugins.save_file' && args.file?.endsWith('.xlsx')) return { ok: true, value: { path: saved, name: saved.split('/').pop() } }
        return { ok: false, error: { code: 'not_found', message: 'offline' } }
      }
      const invoke = async (cmd: string, a: { method: string; args: { file?: string }; path?: string }) => {
        if (cmd === 'watchdog_state') return 'healthy'
        if (cmd === 'reveal_path') fake.revealed.push(a.path)
        if (cmd !== 'tting_task_manager_call') return null
        fake.calls.push({ method: a.method, args: a.args })
        // 실제 서버처럼 틈을 둔다: 그동안 앞 플러그인의 칸이 남아 있다
        if (a.method === 'plugins.frame') await new Promise((done) => setTimeout(done, 80))
        return answer(a.method, a.args)
      }
      const metadata = { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } }
      Object.assign(window, { fake, __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} }, __TAURI_INTERNALS__: { metadata, invoke, transformCallback: () => 1, unregisterCallback: () => {} } })
    },
    { header, saved: SAVED },
  )
  await page.goto(`${APP}/#/plugin?key=shop${more}`)
  const screen = page.locator('[data-screen="plugin"]')
  await expect(screen.frameLocator('iframe').getByText(shows, { exact: true }).first()).toBeVisible()
  return screen
}

test('a plugin that owns its header gets the whole screen', async ({ page }) => {
  const screen = await open(page, 'own')
  await expect(screen.locator('[data-screen-frame]')).toHaveCount(1)
  await expect(screen.locator('[data-screen-head]')).toHaveCount(0)
  const [all, frame] = [await screen.boundingBox(), await screen.locator('iframe').boundingBox()]
  expect(frame).toEqual(all)
})

test('the app draws the title row for other plugins', async ({ page }) => {
  const screen = await open(page, 'app')
  await expect(screen.locator('[data-screen-head]').getByRole('heading', { name: 'Shop' })).toBeVisible()
  expect((await screen.locator('iframe').boundingBox())!.y).toBeGreaterThan((await screen.boundingBox())!.y)
})

test('a file the plugin made is saved, and only the person sees where', async ({ page }) => {
  await open(page, 'own')
  const frame = page.frames().find((f) => f.url().includes('shop.localhost'))!
  const save = (seq: string, extra: object) =>
    frame.evaluate(([s, x]) => (window as unknown as Frame).save(s as string, x as object), [seq, extra] as const)
  const answer = async (seq: string) => {
    const read = () => frame.evaluate((s) => (window as unknown as Frame).got.find((m) => m.kind === 'result' && m.seq === s) ?? null, seq)
    await expect.poll(read).not.toBeNull()
    return read()
  }

  await save('s1', { id: 'other', file: 'tmp/export/발주서.xlsx' })
  expect(await answer('s1')).toEqual({ kind: 'result', seq: 's1', ok: true, value: { name: '발주서 (2).xlsx' } })
  const calls = await page.evaluate(() => (window as unknown as { fake: Fake }).fake.calls.filter((c) => c.method === 'plugins.save_file'))
  expect(calls).toEqual([{ method: 'plugins.save_file', args: { id: 'shop', file: 'tmp/export/발주서.xlsx' } }])

  const toast = page.locator('[data-sonner-toast]').filter({ hasText: 'Saved' })
  await expect(toast).toContainText('발주서 (2).xlsx')
  await toast.getByRole('button', { name: 'Show in file manager' }).click()
  await expect.poll(() => page.evaluate(() => (window as unknown as { fake: Fake }).fake.revealed)).toEqual([SAVED])

  await save('s2', { file: '../../config.yml' })
  expect(await answer('s2')).toMatchObject({ seq: 's2', ok: false, error: { code: 'not_found' } })
  await expect(page.locator('[data-sonner-toast]').filter({ hasText: 'Saved' })).toHaveCount(0)
})

/** 목록과 상세가 있는 플러그인. 자리를 그릴 때마다 알리고, 앱이 준 자리를 그린다 */
const PLACES_PAGE = `<!doctype html><main></main><script>
  let at = '', led = true, routes = []
  const post = (m) => parent.postMessage(m, '*')
  function draw(to, move) {
    document.querySelector('main').innerHTML = to === 'list' ? '<h1>Orders</h1><button id="open">Open 12</button><button id="fast">Open 12 then 13</button>' : '<h1>Order ' + to.split('/')[1] + '</h1><button id="up">Back to orders</button>'
    document.querySelector('#open')?.addEventListener('click', () => draw('list/12', 'push'))
    document.querySelector('#fast')?.addEventListener('click', () => { draw('list/12', 'push'); setTimeout(() => draw('list/13', 'push')) })
    document.querySelector('#up')?.addEventListener('click', () => draw('list', 'back'))
    if (to !== at) post({ kind: 'place', at: to, move: led ? 'replace' : move })
    at = to
    led = false
  }
  addEventListener('message', (e) => {
    const m = e.data ?? {}
    if (m.kind !== 'init' && m.kind !== 'route') return
    routes.push(m.kind + ' ' + (m.route.at ?? ''))
    if (m.kind === 'init') window.places = m.places
    const to = m.route.at ?? ''
    if (m.kind === 'route' && to === at) return
    led = true
    at = to
    draw(to || 'list')
  })
  post({ kind: 'ready' })
</script>`

test('the back and forward buttons of the app go through the places inside a plugin', async ({ page }) => {
  const screen = await open(page, 'own', PLACES_PAGE, 'Orders')
  const inside = screen.frameLocator('iframe')
  const title = inside.getByRole('heading')
  const heading = page.locator('[data-testid="nav-back"]')
  const forward = page.locator('[data-testid="nav-forward"]')
  const at = () => page.evaluate(() => new URLSearchParams(location.hash.split('?')[1]).get('at'))
  await expect.poll(at).toBe('list')

  await inside.getByRole('button', { name: 'Open 12', exact: true }).click()
  await expect(title).toHaveText('Order 12')
  await expect.poll(at).toBe('list/12')
  await heading.click()
  await expect(title).toHaveText('Orders')
  await forward.click()
  await expect(title).toHaveText('Order 12')

  // 플러그인 안의 뒤로 단추는 기록을 되감는다: 목록 앞에 상세가 또 쌓이지 않는다
  await inside.getByRole('button', { name: 'Back to orders' }).click()
  await expect(title).toHaveText('Orders')
  await expect(forward).toBeEnabled()
  await heading.click()
  await expect(screen).toBeHidden()
  await forward.click()
  await expect(title).toHaveText('Orders')

  // 다른 화면에 갔다 와도 보던 자리다
  await inside.getByRole('button', { name: 'Open 12 then 13' }).click()
  await expect(title).toHaveText('Order 13')
  await expect.poll(at).toBe('list/13')
  await page.getByTestId('nav-note').click()
  await expect(screen).toBeHidden()
  await heading.click()
  await expect(title).toHaveText('Order 13')
  await heading.click()
  await expect(title).toHaveText('Order 12')
  await heading.click()
  await expect(title).toHaveText('Orders')

  // 메뉴: 다른 화면에서 누르면 보던 자리, 그 플러그인에서 누르면 첫 화면
  const menu = page.locator('nav').getByRole('button', { name: 'Shop', exact: true })
  await inside.getByRole('button', { name: 'Open 12', exact: true }).click()
  await page.getByTestId('nav-note').click()
  await menu.click()
  await expect(screen).toBeVisible()
  await expect(title).toHaveText('Order 12')
  await menu.click()
  await expect(title).toHaveText('Orders')
  await expect.poll(at).toBe('list')

  // 스스로 옮긴 자리는 되돌려 받지 않는다
  const frame = page.frames().find((f) => f.url().includes('shop.localhost'))!
  const [places, routes] = await frame.evaluate(() => { const w = window as unknown as { places: boolean }; return [w.places, (0, eval)('routes') as string[]] as const })
  expect(places).toBe(true)
  expect(routes).toEqual(['init ', 'route list', 'route list/12', 'route list/12', 'route list', 'route '])
})

test('going straight from one plugin to another keeps where each of them was', async ({ page }) => {
  const screen = await open(page, 'own', PLACES_PAGE, 'Orders')
  const inside = screen.frameLocator('iframe')
  const title = inside.getByRole('heading')
  const menu = (name: string) => page.locator('nav').getByRole('button', { name, exact: true })
  const where = () => page.evaluate(() => { const q = new URLSearchParams(location.hash.split('?')[1]); return `${q.get('key')} ${q.get('at')}` })
  await inside.getByRole('button', { name: 'Open 12', exact: true }).click()
  await expect.poll(where).toBe('shop list/12')
  await menu('Desk').click()
  await expect.poll(where).toBe('desk list')
  await inside.getByRole('button', { name: 'Open 12 then 13' }).click()
  await expect.poll(where).toBe('desk list/13')

  await menu('Shop').click()
  await expect.poll(where).toBe('shop list/12')
  await expect(title).toHaveText('Order 12')
  await page.getByTestId('nav-back').click()
  await expect(title).toHaveText('Order 13')
  expect(await where()).toBe('desk list/13')
  for (const to of ['desk list/12', 'desk list', 'shop list/12', 'shop list']) {
    await page.getByTestId('nav-back').click()
    await expect.poll(where).toBe(to)
    await expect(title).toHaveText(to.endsWith('12') ? 'Order 12' : 'Orders')
  }
})

test('a plugin opens at the place in the address', async ({ page }) => {
  const screen = await open(page, 'own', PLACES_PAGE, 'Order 12', '&at=list%2F12')
  await expect(screen.frameLocator('iframe').getByRole('heading')).toHaveText('Order 12')
})
