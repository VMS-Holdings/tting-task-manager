import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const menu = (page: Page, id: string) => page.getByRole('navigation', { name: 'Settings' }).locator(`[data-menu="${id}"]`)
const toggle = (page: Page) => page.getByRole('switch', { name: 'Turn on Remote' })
const state = (page: Page) => page.locator('[data-remote-state]')

test('Remote is off until it is switched on, says what is stored, and shows the link', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=remote`)
  await expect(page.getByRole('heading', { name: 'Remote', level: 1 })).toBeVisible()
  await expect(page.getByText('See and steer tting-task-manager on this computer from tting on your phone or the web, or from tting-task-manager on your other computers.')).toBeVisible()
  await expect(page.getByText('When Remote is on, what it exchanges is stored on tting servers for up to 1 day. That is only to show it in real time. Anything older is read and sent by this computer.')).toBeVisible()
  await expect(toggle(page)).not.toBeChecked()
  await expect(state(page)).toHaveText('Off')
  await expect(page.getByText('Alex’s MacBook Pro')).toBeVisible()

  await toggle(page).click()
  await expect(toggle(page)).toBeChecked()
  await expect(state(page)).toHaveText('Connected')
  await expect(state(page)).toHaveAttribute('data-remote-state', 'online')

  await toggle(page).click()
  await expect(toggle(page)).not.toBeChecked()
  await expect(state(page)).toHaveText('Off')
})

test('Remote says when the server has none yet, and asks for a tting sign-in', async ({ page }) => {
  await page.goto(`${APP}/?remote=unavailable#/settings?tab=remote`)
  await toggle(page).click()
  await expect(state(page)).toHaveText('Not available right now')

  await menu(page, 'account').click()
  await page.getByRole('button', { name: 'Sign out' }).click()
  await menu(page, 'remote').click()
  await expect(toggle(page)).toBeChecked()
  await expect(state(page)).toHaveText('Sign in to tting first')
})

test('the Remote menu sits under Account and is found by what it stores', async ({ page }) => {
  await page.goto(`${APP}/#/settings`)
  const nav = page.getByRole('navigation', { name: 'Settings' })
  await nav.getByRole('textbox', { name: 'Search settings…' }).fill('1 day')
  await expect(nav.locator('[data-menu]')).toHaveText(['Remote'])
  await menu(page, 'remote').click()
  await expect(page).toHaveURL(/#\/settings\?tab=remote$/)
})

test('terminal approvals say what is stored and wait for Remote', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=remote`)
  const terminal = page.getByRole('switch', { name: 'Also approve Claude Code in the terminal from your phone' })
  await expect(terminal).not.toBeChecked()
  await expect(terminal).toBeDisabled()
  await expect(page.getByText('Turning this on adds a hook to your Claude Code settings. The commands and file contents it asks about pass through tting servers and are stored there for up to 1 day.')).toBeVisible()
  await toggle(page).click()
  await terminal.click()
  await expect(terminal).toBeChecked()
})

test('phone buttons are switched off, added and removed here', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=remote`)
  const lock = page.getByRole('switch', { name: 'Lock the screen' })
  await expect(lock).toBeChecked()
  await lock.click()
  await expect(lock).not.toBeChecked()

  const app = (name: string) => page.locator(`[data-remote-app="${name}"]`)
  await expect(app('Figma')).toContainText('/Applications/Figma.app')
  await page.getByRole('button', { name: 'Add a program' }).click()
  const path = page.getByRole('textbox', { name: 'Program path' })
  await path.fill('/Users/alex/notes.txt')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(page.getByText('That is not a program, so it was not added.')).toBeVisible()
  await path.fill('/Applications/Notes.app')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(app('Notes')).toBeVisible()
  await page.getByRole('button', { name: 'Remove Figma' }).click()
  await expect(app('Figma')).toHaveCount(0)
})
