// 「Slack 용 복사」: 붙여넣으면 제목이 링크가 되고, 앱 안에서도 제목을 눌러 원문을 연다.
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4803'
const LINK = 'https://linear.app/acme/issue/ADS-412'
const TITLE = 'Automate ad billing report — clean up daily aggregation query'
type Spy = { copied: Record<string, string>[]; opened: string[] }

async function spy(page: Page, rich: boolean) {
  await page.addInitScript((rich) => {
    const top = window.top as unknown as Spy
    top.copied ??= []
    top.opened ??= []
    window.open = (url) => (top.opened.push(String(url)), null)
    const clipboard = {
      writeText: async (text: string) => void top.copied.push({ 'text/plain': text }),
      write: async ([item]: ClipboardItem[]) => {
        if (!rich) throw new Error('not allowed')
        const got: Record<string, string> = {}
        for (const type of item!.types) got[type] = await (await item!.getType(type)).text()
        top.copied.push(got)
      },
    }
    Object.defineProperty(navigator, 'clipboard', { value: clipboard })
  }, rich)
}
const seen = (page: Page) => page.evaluate(() => ({ copied: (window as unknown as Spy).copied, opened: (window as unknown as Spy).opened }))
const today = (page: Page) => page.frameLocator('[data-screen="today"] iframe')

test('the scrum copies as rich text, and its titles open the original without starting an edit', async ({ page }) => {
  await spy(page, true)
  await page.goto(`${APP}/#/today`)
  const scrum = today(page).getByTestId('today-scrum')
  await expect(scrum).toContainText(TITLE)
  await expect(scrum).not.toContainText('|')

  await scrum.getByRole('button', { name: 'Copy for Slack' }).click()
  await expect.poll(async () => (await seen(page)).copied.length).toBe(1)
  const [copied] = (await seen(page)).copied
  expect(copied!['text/html']).toContain(`<li><a href="${LINK}">${TITLE}</a>`)
  expect(copied!['text/html']).toMatch(/^<p><b>[^<]+<\/b><\/p><ul>/)
  expect(copied!['text/plain']).toContain(`• ${TITLE} ${LINK}`)
  expect(copied!['text/plain']).not.toMatch(/[*`]/)

  await scrum.getByRole('link', { name: TITLE }).click()
  await expect.poll(async () => (await seen(page)).opened).toEqual([LINK])
  await expect(scrum.locator('textarea')).toHaveCount(0)

  // 링크가 아닌 자리를 누르면 고치기, 키보드로도 된다
  await scrum.getByText('Today', { exact: true }).click({ force: true })
  await expect(scrum.locator('textarea')).toBeFocused()
  await expect(scrum.locator('textarea')).toHaveValue(new RegExp(`<${LINK}\\|`))
  await scrum.locator('textarea').blur()
  await scrum.getByRole('button', { name: 'Edit scrum' }).press('Enter')
  await expect(scrum.locator('textarea')).toBeFocused()
})

test('where rich text is refused, the copy still carries the addresses', async ({ page }) => {
  await spy(page, false)
  await page.goto(`${APP}/#/today`)
  await today(page).getByTestId('today-scrum').getByRole('button', { name: 'Copy for Slack' }).click()
  await expect.poll(async () => (await seen(page)).copied.length).toBe(1)
  expect((await seen(page)).copied[0]).toEqual({ 'text/plain': expect.stringContaining(`${TITLE} ${LINK}`) })
})

test('the weekly summary links its lines and copies the same way', async ({ page }) => {
  await spy(page, true)
  await page.goto(`${APP}/#/note?key=%40summary`)
  const summary = page.frameLocator('[data-screen="note"] iframe')
  await expect(summary.getByRole('link', { name: TITLE })).toBeVisible()
  await summary.getByRole('button', { name: 'Copy for Slack' }).click()
  await expect.poll(async () => (await seen(page)).copied.length).toBe(1)
  expect((await seen(page)).copied[0]!['text/html']).toContain(`<a href="${LINK}">${TITLE}</a>`)
  await summary.getByRole('link', { name: TITLE }).click()
  await expect.poll(async () => (await seen(page)).opened).toEqual([LINK])
})
