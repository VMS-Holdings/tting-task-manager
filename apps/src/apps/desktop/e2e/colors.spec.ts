import { expect, test } from '@playwright/test'

const APP = 'http://127.0.0.1:4803/'

test('앱 아이콘은 side navigation 과 검색 창에서 같은 색이고, 플러그인은 스스로 정한 색을 쓴다', async ({ page }) => {
  await page.goto(`${APP}?lang=ko&theme=light#/today`)
  const nav = page.locator('nav[data-tour=side-nav]')
  const tileOf = (id: string) => nav.getByTestId(`nav-${id}`).locator('[data-tile]')
  for (const [id, color] of [['today', 'amber'], ['tasks', 'coral'], ['chats', 'green'], ['mail', 'blue'], ['people', 'rose'], ['trigger', 'teal'], ['plugins', 'slate']] as const)
    await expect(tileOf(id), id).toHaveAttribute('data-tile', color)
  await expect(nav.getByRole('button', { name: 'Hello' }).locator('[data-tile]')).toHaveAttribute('data-tile', 'amber')
  await page.keyboard.press('Meta+k')
  const row = (name: string) => page.getByRole('dialog').getByRole('option', { name, exact: true }).first().locator('[data-tile]')
  await expect(row('일반 대화')).toHaveAttribute('data-tile', 'green')
  await expect(row('메일')).toHaveAttribute('data-tile', 'blue')
})

test('배경색은 side navigation 과 heading 에만 비치고 본문은 불투명하다', async ({ page }) => {
  await page.goto(`${APP}?lang=ko&theme=light#/tasks`)
  const alpha = (sel: string) => page.locator(sel).first().evaluate((el) => {
    const c = document.createElement('canvas').getContext('2d')!
    c.fillStyle = getComputedStyle(el).backgroundColor
    c.fillRect(0, 0, 1, 1)
    return c.getImageData(0, 0, 1, 1).data[3]!
  })
  await expect(page.locator('[data-wallpaper]')).toHaveCount(1)
  expect(await alpha('nav[data-tour=side-nav]')).toBeLessThan(255)
  expect(await alpha('header[data-tauri-drag-region]')).toBeLessThan(255)
  expect(await alpha('[data-shell-main] main')).toBe(255)
})
