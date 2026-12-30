// 팀에 보내는 의견의 화면 그림: 가린 곳은 나가는 그림에서 검고, 뺀 그림은 나가지 않는다.
import { expect, test, type Locator, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4803'
type Sent = { mime: string; data: string }[]
const reported = (page: Page) => page.evaluate(() => (window as unknown as { __reported?: Sent }).__reported)

async function open(page: Page, seed = 'report') {
  await page.goto(`${APP}/?seed=${seed}#/today`)
  const today = page.frameLocator('[data-screen="today"] iframe')
  await today.getByTestId('my-turn-more').click()
  const turns = today.locator('[data-turn="message"]')
  await expect(turns).toHaveCount(1)
  await turns.getByRole('button', { name: 'See draft' }).click()
  const dialog = page.getByTestId('waiting-report')
  await expect(dialog.getByTestId('report-picture')).toHaveCount(3)
  return { turns, dialog }
}

/** 그림의 비율 자리에서 끈다 */
async function drag(page: Page, img: Locator, from: [number, number], to: [number, number]) {
  await img.scrollIntoViewIfNeeded()
  const b = (await img.boundingBox())!
  await page.mouse.move(b.x + b.width * from[0], b.y + b.height * from[1])
  await page.mouse.down()
  await page.mouse.move(b.x + b.width * to[0], b.y + b.height * to[1], { steps: 6 })
  await page.mouse.up()
}

/** 그림에서 그 비율 자리의 색 */
const colorAt = (page: Page, url: string, at: [number, number]) =>
  page.evaluate(
    async ([src, x, y]) => {
      const img = new Image()
      img.src = src as string
      await img.decode()
      const c = document.createElement('canvas')
      c.width = img.naturalWidth
      c.height = img.naturalHeight
      const g = c.getContext('2d')!
      g.drawImage(img, 0, 0)
      return [...g.getImageData(Math.floor(c.width * (x as number)), Math.floor(c.height * (y as number)), 1, 1).data.slice(0, 3)]
    },
    [url, at[0], at[1]] as const,
  )
const dark = (rgb: number[]) => rgb.every((v) => v < 12)

// 960×600 그림의 빨간 칸: (240, 440) 부터 320×90
const RED: [number, number] = [400 / 960, 485 / 600]

test('a covered spot is black in the picture that goes out, and a removed picture does not go', async ({ page }) => {
  const { turns, dialog } = await open(page)
  await expect(turns).toContainText('Feedback for the tting-task-manager team · written by AI')
  await expect(dialog).toContainText('The finished card has no close button')
  await expect(dialog).toContainText('A button on the card that closes it.')
  await expect(dialog.getByTestId('report-picture').nth(2)).toContainText('can’t be opened')

  const first = dialog.getByRole('img', { name: 'today.png' })
  await expect(first).toHaveAttribute('data-ready')
  expect(dark(await colorAt(page, (await first.getAttribute('src'))!, RED))).toBe(false)
  await drag(page, first, [0.24, 0.72], [0.6, 0.9])
  await expect(dialog.locator('[data-mark="0"]')).toBeVisible()
  await expect(first).toHaveAttribute('data-ready')
  const shown = (await first.getAttribute('src'))!
  expect(dark(await colorAt(page, shown, RED))).toBe(true)

  await dialog.getByRole('button', { name: 'Remove list.png' }).click()
  await expect(dialog.getByTestId('report-picture')).toHaveCount(2)
  await dialog.getByRole('button', { name: 'Send' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(turns).toHaveCount(0)

  const sent = (await reported(page))!
  expect(sent).toHaveLength(1)
  // 보인 그림이 곧 나간 그림이다
  expect(`data:${sent[0]!.mime};base64,${sent[0]!.data}`).toBe(shown)
})

test('a cover can be taken off again', async ({ page }) => {
  const { dialog } = await open(page)
  const first = dialog.getByRole('img', { name: 'today.png' })
  await expect(first).toHaveAttribute('data-ready')
  await drag(page, first, [0.24, 0.72], [0.6, 0.9])
  const cover = dialog.locator('[data-mark="0"]')
  await cover.click()
  await expect(cover).toHaveCount(0)
  await expect(first).toHaveAttribute('data-ready')
  expect(dark(await colorAt(page, (await first.getAttribute('src'))!, RED))).toBe(false)
})

test('when it cannot be sent the window stays, with what was covered', async ({ page }) => {
  const { dialog } = await open(page, 'report-off')
  const first = dialog.getByRole('img', { name: 'today.png' })
  await expect(first).toHaveAttribute('data-ready')
  await drag(page, first, [0.24, 0.72], [0.6, 0.9])
  await dialog.getByRole('button', { name: 'Send' }).click()
  await expect(dialog).toContainText('Try again tomorrow.')
  await expect(dialog.locator('[data-mark="0"]')).toBeVisible()
  await expect(dialog.getByRole('button', { name: 'Send' })).toBeEnabled()
  expect(await reported(page)).toBeUndefined()
})

test('deleting it sends nothing', async ({ page }) => {
  const { turns, dialog } = await open(page)
  await dialog.getByRole('button', { name: 'Delete' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(turns).toHaveCount(0)
  expect(await reported(page)).toBeUndefined()
})
