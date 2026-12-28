// 답하는 중이라는 줄: 보내자마자 뜨고, 방을 옮겼다 오거나 줄 선 말로 넘어가도 답이 끝날 때까지 남는다
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4803'
const progress = (page: Page) => page.getByTestId('chat-progress')
const QUEUED = 'Starts after the current answer'

const PLACES = [
  { name: 'task chat', url: '#/rooms?task=%23T1002', away: '#/rooms?task=%23T1004', input: '[data-testid=task-composer]' },
  { name: 'general chat', url: '#/chats?session=S3003', away: '#/chats?session=S3005', input: '[data-float-composer]' },
  { name: 'Run', url: '#/rooms?task=%23T1001&run=R4001', away: '#/rooms?task=%23T1002', input: '[data-testid=run-composer]' },
]
const typed = (page: Page, at: string) => page.locator(at).locator('[data-rich-input]')

async function say(page: Page, at: string, text: string) {
  await typed(page, at).click()
  await page.keyboard.type(text)
  await page.keyboard.press('Enter')
}
const move = (page: Page, hash: string) => page.evaluate((h) => void (location.hash = h), hash)

/** 시계를 세우고 시험이 보낸 만큼만 흐르게 한다: 고정 자료의 답은 몇 초면 끝난다 */
async function open(page: Page, url: string, at: string) {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.clock.install({ time: new Date('2026-12-28T10:00:00') })
  await page.goto(`${APP}/${url}`)
  await expect(typed(page, at)).toBeVisible()
  await page.clock.pauseAt(new Date('2026-12-28T10:01:00'))
}

for (const place of PLACES)
  test(`${place.name}: shows what it is doing until the last queued message is answered`, async ({ page }) => {
    await open(page, place.url, place.input)
    await say(page, place.input, 'Check the totals')
    await expect(progress(page)).toHaveText('Thinking0:00')
    await page.clock.runFor(600)
    await expect(progress(page)).toHaveText('Running ReadCheck related files0:001 step')
    await say(page, place.input, 'Then list them')
    await page.clock.runFor(1000)
    await expect(page.getByText(QUEUED)).toHaveCount(1)
    await expect(progress(page)).toContainText(/^Running Agent.*0:012 steps$/)

    await move(page, place.away)
    await expect(page.getByText(QUEUED)).toHaveCount(0)
    await move(page, place.url)
    await expect(page.getByText(QUEUED)).toHaveCount(1)
    await expect(progress(page)).toContainText(/^Running Agent.*0:012 steps$/)
    await page.clock.runFor(500)
    await expect(progress(page)).toHaveText('Writing the answer0:022 steps')

    // 앞 답이 끝나고 줄 선 말의 답이 시작된다: 지난 시간은 처음부터 다시 센다
    await expect(async () => {
      await page.clock.runFor(100)
      await expect(page.getByText(QUEUED)).toHaveCount(0, { timeout: 100 })
    }).toPass()
    await expect(progress(page)).toContainText('0:00')
    await page.clock.runFor(10_000)
    await expect(progress(page)).toHaveCount(0)
  })

test('an answer can be stopped after coming back to the room', async ({ page }) => {
  const [url, input] = ['#/rooms?task=%23T1002', '[data-testid=task-composer]']
  await open(page, url, input)
  await say(page, input, 'Check the totals')
  await expect(progress(page)).toBeVisible()
  await move(page, '#/rooms?task=%23T1004')
  await expect(progress(page)).toHaveCount(0)
  await move(page, url)
  await page.locator(input).getByRole('button', { name: 'Stop' }).click()
  await expect(progress(page)).toHaveCount(0)
  await expect(page.locator(input).getByRole('button', { name: 'Send' })).toBeVisible()
})
