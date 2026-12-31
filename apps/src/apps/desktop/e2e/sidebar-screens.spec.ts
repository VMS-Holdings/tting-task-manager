// 설정 → 모양 「사이드바」: 끈 화면은 사이드바와 검색의 바로 가기에서 빠지고, 주소로는 그대로 열린다.
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const link = (page: Page, name: string) => page.getByRole('navigation', { name: 'Main navigation' }).getByRole('button', { name: new RegExp(`^${name}( \\d+)?$`) })

test('a screen turned off leaves the sidebar and the jump list, and still opens from its address', async ({ page }) => {
  await page.goto(`${APP}/#/tasks`)
  await expect(link(page, 'Graph')).toBeVisible()
  await page.goto(`${APP}/#/settings?tab=appearance`)
  const toggle = page.getByTestId('screen-graph')
  await expect(toggle).toBeChecked()
  await toggle.click()
  await expect(toggle).not.toBeChecked()

  await page.evaluate(() => (location.hash = '#/tasks'))
  await expect(link(page, 'Note')).toBeVisible()
  await expect(link(page, 'Graph')).toHaveCount(0)
  await page.keyboard.press('Meta+k')
  const search = page.getByRole('dialog')
  await expect(search.getByRole('option', { name: 'Note', exact: true })).toBeVisible()
  await expect(search.getByRole('option', { name: 'Graph', exact: true })).toHaveCount(0)
  await page.keyboard.press('Escape')

  await page.evaluate(() => (location.hash = '#/graph'))
  await expect(page.locator('[data-screen="graph"]')).toBeVisible()
  await expect(link(page, 'Graph')).toBeVisible()
  await page.evaluate(() => (location.hash = '#/tasks'))
  await expect(link(page, 'Graph')).toHaveCount(0)
})
