// 파일 화면: 공유한 폴더의 파일을 만들고 옮기고 지운다. 글 파일은 그 확장자를 여는 플러그인으로 연다.
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4803'
const screen = (page: Page) => page.locator('[data-screen="disk"]')
const entry = (page: Page, name: string) => screen(page).locator(`[data-entry="${name}"]`)
const pane = (page: Page) => screen(page).getByTestId('disk-pane')
const pick = (page: Page, item: string) => page.getByTestId('disk-menu').getByText(item, { exact: true }).click()
const nav = (page: Page) => page.getByTestId('nav-disk')

async function openFolder(page: Page, name: string) {
  await page.goto(`${APP}/#/disk`)
  await screen(page).getByTestId('disk-roots').getByText(name, { exact: true }).click()
}

/** 파일이 없는 아래쪽 빈 곳을 우클릭한다 */
async function menuOnBlank(page: Page) {
  const box = (await pane(page).boundingBox())!
  await page.mouse.click(box.x + box.width / 2, box.y + box.height - 20, { button: 'right' })
}

test('a file is copied into an empty new folder, and moved to the trash', async ({ page }) => {
  await openFolder(page, 'contracts')
  await screen(page).getByTestId('disk-new-folder').click()
  await screen(page).getByRole('textbox', { name: 'Rename' }).fill('Signed')
  await page.keyboard.press('Enter')
  await expect(entry(page, 'Signed')).toBeVisible()

  await entry(page, 'checklist.txt').click({ button: 'right' })
  await pick(page, 'Copy')
  await entry(page, 'Signed').dblclick()
  await expect(pane(page)).toContainText('This folder is empty')
  await menuOnBlank(page)
  await pick(page, 'Paste')
  await expect(entry(page, 'checklist.txt')).toBeVisible()

  await entry(page, 'checklist.txt').click()
  await page.keyboard.press('Delete')
  await expect(entry(page, 'checklist.txt')).toHaveCount(0)
  await screen(page).getByRole('button', { name: 'contracts', exact: true }).click()
  await expect(entry(page, 'checklist.txt')).toBeVisible()
})

test('a file dropped on a folder moves into it', async ({ page }) => {
  await openFolder(page, 'contracts')
  await entry(page, 'partners.csv').dragTo(entry(page, '2026'))
  await expect(entry(page, 'partners.csv')).toHaveCount(0)
  await entry(page, '2026').dblclick()
  await expect(entry(page, 'partners.csv')).toBeVisible()
})

test('a text file opens in the plugin for its extension, and Files stays selected', async ({ page }) => {
  await openFolder(page, 'contracts')
  await entry(page, 'kickoff.slides.md').dblclick()
  await expect(page).toHaveURL(/#\/plugin\?.*key=slide&/)
  await expect(nav(page)).toHaveAttribute('aria-current', 'page')
  await page.getByTestId('nav-back').click()
  await entry(page, 'checklist.txt').dblclick()
  await expect(page).toHaveURL(/#\/plugin\?.*key=notepad&/)
})

test('a plugin that ships with the app is turned off, not removed', async ({ page }) => {
  await page.goto(`${APP}/#/plugins?key=notepad`)
  const at = page.locator('[data-screen="plugins"]')
  await expect(at.getByRole('heading', { name: 'Notepad' })).toBeVisible()
  await expect(at.getByText('Repository', { exact: true })).toHaveCount(0)
  await at.getByRole('tab', { name: 'Settings' }).click()
  await expect(at.getByRole('button', { name: 'Remove' })).toHaveCount(0)
  await at.getByRole('switch').first().click()
  await expect(at.getByRole('switch').first()).not.toBeChecked()

  await openFolder(page, 'contracts')
  await entry(page, 'checklist.txt').dblclick()
  await expect(page).toHaveURL(/#\/disk\?/)
})
