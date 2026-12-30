// ⌘[ · ⌘] (Windows · Linux 는 Ctrl): 초점이 다른 문서(플러그인 · HTML 결과물) 안에 있어도 화면 기록을 오간다
import { readFileSync } from 'node:fs'
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4803/'
const KEYS = readFileSync(new URL('../src/parts/send-keys.js', import.meta.url), 'utf8').trim()
const CSP = (JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8')) as { app: { security: { csp: string } } }).app.security.csp

const visit = (page: Page, hash: string) => page.evaluate((h) => void (location.hash = h), hash)

async function walk(page: Page, from: RegExp, to: RegExp, inside: () => Promise<void>) {
  for (const mod of ['Meta', 'Control']) {
    await expect(page).toHaveURL(to)
    await inside()
    await page.keyboard.press(`${mod}+[`)
    await expect(page).toHaveURL(from)
    await page.keyboard.press(`${mod}+]`)
    await expect(page).toHaveURL(to)
  }
}

test('from inside a plugin', async ({ page }) => {
  await page.route('http://tting-task-manager-plugin.shop.localhost/**', (r) =>
    r.fulfill({ contentType: 'text/html', body: `<!doctype html><script>${KEYS}</script><p>shop</p><input aria-label="Search">` }),
  )
  await page.addInitScript(() => {
    if (window !== window.top) return
    const info = { id: 'shop', name: 'Shop', entry: 'index.html', version: '0.1.0', dev: false, lang: 'en', dir: 'ltr', locale_messages: {}, header: 'own' }
    const settings = { platform: 'windows-x64', telemetry: { usage: false }, assistant: { call: false } }
    const answer: Record<string, unknown> = { 'plugins.frame': info, 'settings.get': settings }
    const invoke = async (cmd: string, a: { method: string }) => {
      if (cmd === 'watchdog_state') return 'healthy'
      if (cmd !== 'tting_task_manager_call') return null
      return a.method in answer ? { ok: true, value: answer[a.method] } : { ok: false, error: { code: 'not_found', message: 'offline' } }
    }
    const metadata = { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } }
    Object.assign(window, { __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} }, __TAURI_INTERNALS__: { metadata, invoke, transformCallback: () => 1, unregisterCallback: () => {} } })
  })
  await page.goto(`${APP}#/help`)
  await visit(page, '#/plugin?key=shop')
  const inside = page.frameLocator('iframe[data-plugin-frame="shop"]')
  await walk(page, /#\/help$/, /#\/plugin\?key=shop$/, () => inside.getByText('shop').click())
  const box = inside.getByRole('textbox', { name: 'Search' })
  await box.click()
  await page.keyboard.type('[1]')
  await expect(box).toHaveValue('[1]')
  await expect(page).toHaveURL(/#\/plugin\?key=shop$/)
  await page.keyboard.press('Meta+[')
  await expect(page).toHaveURL(/#\/help$/)
})

async function openHtml(page: Page) {
  await page.setViewportSize({ width: 1600, height: 960 })
  await page.goto(`${APP}?seed=topics#/help`)
  await visit(page, '#/chats?session=S3003')
  await page.getByTestId('output-card').filter({ hasText: 'report.md' }).getByRole('button').click()
  const files = page.getByTestId('files-pane')
  await files.getByRole('tab', { name: /report\.html/ }).click()
  return files
}
const HELP = /#\/help$/
const CHAT = /#\/chats\?session=S3003$/

test('from inside an HTML file, with its scripts off and on', async ({ page }) => {
  const files = await openHtml(page)
  const off = files.frameLocator('[data-testid="file-page"]').locator('#n')
  await expect(off).toHaveText('39.63 M rows')
  await walk(page, HELP, CHAT, () => off.click())
  await files.getByRole('button', { name: 'Turn on scripts' }).click()
  const on = files.frameLocator('[data-testid="file-live"]').locator('#n')
  await expect(on).toHaveText('39.63 M rows, 3.8% less')
  await walk(page, HELP, CHAT, () => on.click())
})

test('from inside an HTML file under the policy of the app window', async ({ page }) => {
  await page.route(
    (url) => url.pathname === '/' && url.port === new URL(APP).port,
    async (r) => {
      const got = await r.fetch()
      await r.fulfill({ response: got, headers: { ...got.headers(), 'content-security-policy': CSP } })
    },
  )
  const files = await openHtml(page)
  expect(await page.evaluate(() => fetch('/').then((r) => r.headers.get('content-security-policy')))).toBe(CSP)
  await walk(page, HELP, CHAT, () => files.frameLocator('[data-testid="file-page"]').locator('#n').click())
})
