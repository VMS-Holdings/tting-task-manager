import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const STUDIO = '0190b000-0000-7000-8000-000000000001'
const computers = (page: Page) => page.getByTestId('computer-row')
const typed = (page: Page) => page.getByTestId('away-composer').locator('[data-rich-input]')

test('with no other computer there is no menu, and the screen says how to add one', async ({ page }) => {
  await page.goto(`${APP}/#/tasks`)
  await expect(page.getByRole('navigation', { name: 'Main navigation' }).getByRole('button').filter({ hasText: 'Automations' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'My computers' })).toHaveCount(0)
  await expect(page.getByTestId('run-on')).toHaveCount(0)
  await page.goto(`${APP}/#/computers`)
  await expect(page.getByText('No other computers yet')).toBeVisible()
})

test('My computers lists the others, and one that is off says what to do', async ({ page }) => {
  await page.goto(`${APP}/?seed=computers#/tasks`)
  await page.getByRole('button', { name: 'My computers' }).click()
  await expect(computers(page)).toHaveCount(2)
  await expect(computers(page).first()).toContainText('Studio Mac')
  await expect(page.getByText('Pick a task or a chat on the left')).toBeVisible()
  await computers(page).filter({ hasText: 'Home PC' }).click()
  await expect(page.getByText('Not connected to that computer')).toBeVisible()
  await expect(page.getByPlaceholder('Search tasks on that computer')).toHaveCount(0)
})

test('a task on the other computer opens here, and a message goes to that computer', async ({ page }) => {
  await page.goto(`${APP}/?seed=computers#/computers?key=${STUDIO}`)
  const tasks = page.locator('section').filter({ has: page.getByRole('heading', { name: 'Tasks' }) })
  await expect(tasks.getByRole('button').first()).toBeVisible()
  await tasks.getByRole('button').first().click()
  await expect(page).toHaveURL(new RegExp(`#/computers\\?task=.*&key=${STUDIO}`))
  await expect(page.getByTestId('away-where')).toHaveText('Studio Mac')
  await typed(page).click()
  await page.keyboard.type('Check the numbers again')
  await page.keyboard.press('Enter')
  await expect(page.getByText('Check the numbers again')).toBeVisible()
  await expect(typed(page)).toHaveText('')
})

test('searching finds tasks on that computer', async ({ page }) => {
  await page.goto(`${APP}/?seed=computers#/computers?key=${STUDIO}`)
  await page.getByPlaceholder('Search tasks on that computer').fill('zzzz-nothing')
  await expect(page.getByText('No matching tasks')).toBeVisible()
  await expect(page.getByText('Recent chats')).toHaveCount(0)
})

test('a new task can be made on the other computer', async ({ page }) => {
  await page.goto(`${APP}/?seed=computers#/tasks`)
  const run = page.getByTestId('run-on')
  await page.locator('[data-tour="float-composer"]').click()
  await expect(run).toHaveText('This computer')
  await run.click()
  await expect(page.getByRole('menuitemradio', { name: /Home PC/ })).toBeDisabled()
  await page.getByRole('menuitemradio', { name: /Studio Mac/ }).click()
  await expect(run).toHaveText('Studio Mac')
  await page.locator('[data-tour="float-composer"] [data-rich-input]').click()
  await page.keyboard.type('Write the release note')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(new RegExp(`#/computers\\?task=.*&key=${STUDIO}`))
  await expect(page.getByTestId('away-where')).toHaveText('Studio Mac')
  await expect(page.getByText('Write the release note').first()).toBeVisible()
})
