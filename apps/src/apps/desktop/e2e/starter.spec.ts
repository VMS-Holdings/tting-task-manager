// 설정 → 비서 세팅: 켠 것이 자동화 · 설정에 그대로 남고, 오늘 화면의 안내가 여기로 이끈다.
import { expect, type Page, test } from '@playwright/test'

const APP = 'http://127.0.0.1:4803'
const page_ = (page: Page) => page.locator('[data-screen="settings"]')
const row = (page: Page, id: string) => page_(page).locator(`[data-starter="${id}"]`)
const progress = (page: Page) => page_(page).getByTestId('starter-progress')
const auto = (page: Page) => page.frameLocator('[data-screen="trigger"] iframe')
const today = (page: Page) => page.frameLocator('[data-screen="today"] iframe')

test('the card on Today opens the setup, and closing it keeps the setup in Settings', async ({ page }) => {
  await page.goto(`${APP}/#/today`)
  const card = today(page).getByTestId('starter-card')
  await expect(card).toContainText('4 / 14')
  await card.getByRole('button', { name: 'Continue' }).click()
  await expect(page).toHaveURL(/#\/settings\?tab=starter$/)
  await expect(progress(page)).toHaveText('4 of 14 are on')
  await page.keyboard.press('Escape')
  await card.getByRole('button', { name: 'Close the assistant setup guide' }).click()
  await expect(card).toHaveCount(0)
})

test('while Get started is open the card waits', async ({ page }) => {
  await page.goto(`${APP}/?seed=empty#/today`)
  await expect(today(page).getByTestId('getting-started')).toBeVisible()
  await expect(today(page).getByTestId('starter-card')).toHaveCount(0)
})

test('a daily job is made once, keeps its edits when switched off and on, and shows up in Automations', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=starter`)
  const brief = row(page, 'brief').getByRole('switch')
  await expect(brief).not.toBeChecked()
  await brief.click()
  await expect(brief).toBeChecked()
  await expect(progress(page)).toHaveText('5 of 14 are on')
  await expect(row(page, 'brief')).toContainText('Every day 08:00')
  await brief.click()
  await expect(brief).not.toBeChecked()
  await brief.click()
  await expect(brief).toBeChecked()
  await row(page, 'brief').getByRole('button', { name: 'Edit' }).click()
  await expect(page).toHaveURL(/#\/trigger\?.*tab=scheduler/)
  await expect(auto(page).locator('[data-row]').filter({ hasText: 'Every day 08:00' })).toHaveCount(1)
})

test('Turn all on switches every daily item on', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=starter`)
  const all = page_(page).getByRole('button', { name: 'Turn all on' })
  await all.click()
  for (const id of ['brief', 'events', 'offers', 'saved', 'weekly']) await expect(row(page, id).getByRole('switch')).toBeChecked()
  await expect(progress(page)).toHaveText('9 of 14 are on')
  await expect(all).toBeDisabled()
})

test('what I write about myself is saved when I leave the box', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=starter`)
  await page_(page).getByRole('textbox', { name: 'How I write' }).fill('Short and polite')
  await page_(page).getByRole('textbox', { name: 'What I dislike' }).focus()
  await expect(progress(page)).toHaveText('5 of 14 are on')
  await page_(page).getByRole('textbox', { name: 'How I write' }).fill('')
  await page_(page).getByRole('textbox', { name: 'What I dislike' }).focus()
  await expect(progress(page)).toHaveText('4 of 14 are on')
})

test('Try it opens a new chat with the request written but not sent', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=starter`)
  await row(page, 'draft').getByRole('button', { name: 'Try it' }).click()
  await expect(page).toHaveURL(/#\/chats\?session=/)
  await expect(page.getByText('Pick one mail or message that is waiting for my reply').first()).toBeVisible()
})

test('a result notification opens the history of that job', async ({ page }) => {
  await page.goto(`${APP}/#/trigger?tab=scheduler&ref=J701&key=result`)
  const history = auto(page).getByRole('dialog')
  await expect(history).toContainText('Look at these first today')
  await page.keyboard.press('Escape')
  await expect(history).toHaveCount(0)
  await expect(page).not.toHaveURL(/key=result/)
})
