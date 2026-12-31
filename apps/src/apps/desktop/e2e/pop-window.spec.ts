// 할 일 방의 Run · 결과물을 새 창으로 떼어 내고 앱 창으로 되돌린다. 브라우저에서는 팝업 창이다
import { expect, test, type Locator, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const pane = (page: Page, id: string) => page.locator(`[data-pane="${id}"]`)

test.beforeEach(async ({ page }) => page.setViewportSize({ width: 1600, height: 960 }))

async function dragOut(page: Page, from: Locator) {
  const a = (await from.boundingBox())!
  await page.mouse.move(a.x + Math.min(a.width / 2, 40), a.y + a.height / 2)
  await page.mouse.down()
  await page.mouse.move(a.x + 60, a.y + a.height / 2 + 12, { steps: 4 })
  await page.mouse.move(1660, 400, { steps: 8 })
  await expect(page.locator('[data-pane-ghost][data-out]')).toContainText('Drop to open in a new window')
  const opened = page.waitForEvent('popup')
  await page.mouse.up()
  return opened
}

test('a Run dropped outside the app gets its own window with what I was writing, and goes back', async ({ page }) => {
  await page.goto(`${APP}/#/rooms?task=%23T1001&run=R4001`)
  const box = page.getByTestId('run-composer').locator('[contenteditable=true]')
  await box.click()
  await page.keyboard.type('half a thought')
  const win = await dragOut(page, pane(page, 'run:R4001').getByTestId('run-name'))
  await expect(win.getByTestId('pop-window')).toBeVisible()
  await expect(win).toHaveTitle(/^Run A — /)
  await expect(win.getByTestId('run-name')).toHaveText('Run A')
  await expect(win.getByRole('tab', { name: 'Run B' })).toHaveCount(0)
  const there = win.getByTestId('run-composer').locator('[contenteditable=true]')
  await expect(there).toContainText('half a thought')
  // 앱 창에서는 그 칸이 닫혀 Run 목록이 보인다
  await expect(pane(page, 'run:R4001')).toHaveCount(0)
  await expect(pane(page, 'list')).toBeVisible()

  await there.click()
  await win.keyboard.press('End')
  await win.keyboard.type(' and more')
  const closed = win.waitForEvent('close')
  await win.waitForTimeout(300)
  await win.getByTestId('pop-return').click()
  await closed
  await expect(pane(page, 'run:R4001')).toBeVisible()
  await expect(box).toContainText('half a thought and more')
})

test('a Run card that is not open can be dropped outside, and the panes stay as they were', async ({ page }) => {
  await page.goto(`${APP}/#/rooms?task=%23T1001&run=R4001`)
  await expect(pane(page, 'run:R4001')).toBeVisible()
  const win = await dragOut(page, pane(page, 'run:R4001').getByRole('tab', { name: 'Run B' }))
  await expect(win.getByTestId('run-name')).toHaveText('Run B')
  await expect(pane(page, 'run:R4001')).toBeVisible()
  await expect(page.locator('[data-pane]')).toHaveCount(1)
})

test('dragging that window onto the heading of the app brings it back, and nowhere else', async ({ page }) => {
  await page.goto(`${APP}/#/rooms?task=%23T1001&run=R4001`)
  const win = await dragOut(page, pane(page, 'run:R4001').getByTestId('run-name'))
  await win.getByTestId('run-composer').locator('[contenteditable=true]').click()
  await win.keyboard.type('half a thought')
  await win.waitForTimeout(300)
  // 창 끌기는 데스크톱이 본다. 여기서는 데스크톱이 알리는 말을 넣는다
  const over = (at: [number, number] | null, dropped = false) =>
    page.evaluate((o) => new BroadcastChannel('tting-task-manager://peer').postMessage({ from: 'desktop', over: o }), { id: 'run:R4001', at, dropped })
  const hint = page.getByText('Drop to return it to the app window')
  const heading: [number, number] = [0.6, 0.02]
  const body: [number, number] = [0.6, 0.5]

  await expect(hint).toBeHidden()
  await over(heading)
  await expect(hint).toBeVisible()
  await over(body)
  await expect(hint).toBeHidden()
  await over(heading)
  await over(null)
  await expect(hint).toBeHidden()
  // 사이드바 위는 heading 이 아니다
  await over([0.02, 0.02])
  await over(body, true)
  await over([0.02, 0.02], true)
  await win.waitForTimeout(200)
  await expect(hint).toBeHidden()
  await expect(win.getByTestId('run-name')).toBeVisible()
  await expect(pane(page, 'run:R4001')).toHaveCount(0)

  const closed = win.waitForEvent('close')
  await over(heading)
  await over(heading, true)
  await closed
  await expect(hint).toBeHidden()
  await expect(pane(page, 'run:R4001')).toBeVisible()
  await expect(page.getByTestId('run-composer').locator('[contenteditable=true]')).toContainText('half a thought')
})

test('the Split menu opens an output in its own window, and links there open in the app', async ({ page }) => {
  await page.goto(`${APP}/#/rooms?task=%23T1002&out=PV4`)
  await pane(page, 'out:PV4').getByTestId('pane-split').click()
  const opened = page.waitForEvent('popup')
  await page.getByTestId('pane-pop').click()
  const win = await opened
  await expect(win.getByTestId('output-view')).toBeVisible()
  await expect(win.getByTestId('output-tab')).toHaveCount(1)
  await expect(win.getByTestId('output-tab')).toContainText('cvr-card-notes.md')
  await expect(pane(page, 'out:PV4')).toHaveCount(0)
  await win.getByTestId('pop-return').click()
  await expect(page).toHaveURL(/out=PV4/)
})

test('a window whose Run is gone says so', async ({ page }) => {
  await page.goto(`${APP}/#/pop?task=%23T1001&run=NOPE`)
  await expect(page.getByText('This is no longer here')).toBeVisible()
})
