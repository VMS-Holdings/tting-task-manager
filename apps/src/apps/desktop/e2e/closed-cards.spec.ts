// 할 일 방의 카드 닫기: 「이 할 일을 끝낼까요?」 · 「Run 이 멈췄어요」는 카드만 사라지고, 할 일과 Run 은 그대로다
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4803'
const room = (page: Page) => page.locator('[data-screen="rooms"]')
const finish = (page: Page) => room(page).getByRole('status').filter({ hasText: 'Finish this task?' })
const stopped = (page: Page) => room(page).getByRole('alert').filter({ hasText: 'The run stopped' })
const visit = (page: Page, hash: string) => page.evaluate((h) => void (location.hash = `#/${h}`), hash)

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  // 고정 자료의 시각은 연 때를 기준으로 만든다: 다시 읽어도 같은 오류이게 멈춘다
  await page.clock.setFixedTime(new Date('2026-12-30T06:00:00Z'))
})

test('closing the two cards hides only the cards, also after coming back and after a restart', async ({ page }) => {
  await page.goto(`${APP}/#/rooms?task=%23T1006&run=R4004`)
  await expect(finish(page)).toBeVisible()
  await expect(stopped(page)).toContainText('worktree conflict')
  const pane = room(page).locator('[data-task-head]')
  const before = (await pane.getByTestId('task-head-scroll').boundingBox())!.height

  await finish(page).getByRole('button', { name: 'Close' }).click()
  await expect(finish(page)).toHaveCount(0)
  await expect(stopped(page)).toBeVisible()
  await stopped(page).getByRole('button', { name: 'Close' }).click()
  await expect(stopped(page)).toHaveCount(0)

  // 할 일은 닫히지 않고, Run 의 상태와 다시 시작 단추도 남는다
  const kept = async () => {
    await expect(pane).toContainText('In Review')
    await expect(room(page).getByRole('button', { name: 'Restart' })).toBeVisible()
    await expect(room(page).getByText('Failed', { exact: true }).first()).toBeVisible()
    await expect(finish(page)).toHaveCount(0)
    await expect(stopped(page)).toHaveCount(0)
  }
  await kept()
  expect((await pane.getByTestId('task-head-scroll').boundingBox())!.height).toBeGreaterThanOrEqual(before)

  await visit(page, 'rooms?task=%23T1001')
  await expect(pane).toContainText('billing')
  await visit(page, 'rooms?task=%23T1006&run=R4004')
  await kept()
  await page.reload()
  await kept()
})

test('a new error brings the card back', async ({ page }) => {
  await page.goto(`${APP}/#/rooms?task=%23T1006&run=R4004`)
  await stopped(page).getByRole('button', { name: 'Close' }).click()
  await expect(stopped(page)).toHaveCount(0)
  // 같은 Run 이 나중에 또 멈췄다
  await page.clock.setFixedTime(new Date('2026-12-30T07:00:00Z'))
  await page.reload()
  await expect(stopped(page)).toContainText('worktree conflict')
})
