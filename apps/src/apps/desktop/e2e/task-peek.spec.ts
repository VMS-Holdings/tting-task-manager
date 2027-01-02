// 할 일 옆 칸: 보드 · 목록에서 할 일을 누르면 화면을 떠나지 않고 옆에 열린다. 연 할 일은 주소의 `task` 가 정한다.
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const view = (page: Page) => page.frameLocator('[data-screen="tasks"] iframe')
const card = (page: Page, text: string) => view(page).locator('[data-task-card]', { hasText: text })
const peek = (page: Page) => page.getByTestId('task-peek')

test('a card opens beside the board, another card replaces it, and Back goes to the one before', async ({ page }) => {
  await page.goto(`${APP}/#/tasks`)
  await card(page, 'Conversion pixel fires twice').click()
  await expect(page).toHaveURL(/#\/tasks\?task=%23T1006$/)
  await expect(peek(page)).toContainText('Conversion pixel fires twice')
  await expect(card(page, 'Draft onboarding checklist')).toBeVisible()
  // 할 일 대화의 입력이 옆 칸에 있으므로 떠 있는 입력은 숨는다
  await expect(peek(page).getByTestId('task-composer')).toBeVisible()
  await expect(page.locator('[data-float]')).toHaveCount(0)

  await card(page, 'Draft onboarding checklist').click()
  await expect(peek(page)).toContainText('Draft onboarding checklist for new advertisers')
  await expect(page).toHaveURL(/task=%23T1005$/)
  await page.getByRole('button', { name: 'Back', exact: true }).click()
  await expect(peek(page)).toContainText('Conversion pixel fires twice')
})

test('Escape, × and N put it away; the address opens it again', async ({ page }) => {
  await page.goto(`${APP}/#/tasks?task=%23T1006`)
  await expect(peek(page)).toContainText('Conversion pixel fires twice')
  await peek(page).getByRole('button', { name: 'Close' }).first().click()
  await expect(peek(page)).toHaveCount(0)
  await expect(page).toHaveURL(/#\/tasks$/)

  // 초점이 보기 칸(iframe) 안에 있어도 Esc 로 닫힌다
  await card(page, 'Conversion pixel fires twice').click()
  await expect(peek(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(peek(page)).toHaveCount(0)

  await card(page, 'Conversion pixel fires twice').click()
  await expect(peek(page)).toBeVisible()
  await page.keyboard.press('n')
  await expect(peek(page)).toHaveCount(0)
  await expect(page.locator('[data-float] [data-rich-input]')).toBeFocused()
})

test('a list row opens beside the list, and Open room goes to the full room', async ({ page }) => {
  await page.goto(`${APP}/#/tasks?key=window.list`)
  await view(page).getByText('Conversion pixel fires twice').click()
  await expect(peek(page)).toContainText('Conversion pixel fires twice')
  await expect(view(page).getByText('Draft onboarding checklist')).toBeVisible()
  await peek(page).getByRole('button', { name: 'Open room' }).click()
  await expect(page).toHaveURL(/#\/rooms\?task=%23T1006$/)
})

test('what is changed in the panel shows on the card at once', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${APP}/#/tasks`)
  const c = card(page, 'Taxonomy of ad creative rejection reasons')
  await c.click()
  await peek(page).getByTestId('task-assignee').click()
  await page.getByRole('menuitemradio', { name: 'Sarah Brooks' }).click()
  await expect(c).toContainText('Sarah Brooks')
  await expect(peek(page).getByTestId('task-assignee')).toHaveText('Sarah Brooks')
})
