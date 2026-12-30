// 답 도중에 끝난 문단은 서버가 도구를 쓰기 전에 기록에 남긴다. 그 기록을 읽은 뒤에도 흘러나온 글에 남아 있으면 같은 문단이 두 번 보인다
import { expect, test, type Page } from '@playwright/test'
import { openPane, PANES, viewport, work } from './chat-work'

const ALPHA = 'Alpha shipped 412 containers on Monday.'
const TAIL = 'and the crane crew finished two hours early.'
const BETA = 'Beta picked 97 crates of pears.'

const lines = (page: Page, text: string) => viewport(page).locator('p').filter({ hasText: text })

/** 프레임마다 그 글이 든 문단 수를 세어, 가장 많았던 때와 처음 보인 뒤 가장 적었던 때를 남긴다 */
async function watch(page: Page, text: string) {
  await page.evaluate((t) => {
    const seen = ((window as unknown as { __seen: { most: number; fewest: number } }).__seen = { most: 0, fewest: Infinity })
    const tick = () => {
      const n = [...document.querySelectorAll('[data-radix-scroll-area-viewport] p')].filter((p) => p.textContent?.includes(t)).length
      seen.most = Math.max(seen.most, n)
      if (seen.most) seen.fewest = Math.min(seen.fewest, n)
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  }, text)
  return () => page.evaluate(() => (window as unknown as { __seen: { most: number; fewest: number } }).__seen)
}

for (const pane of PANES) {
  test(`${pane.name}: a paragraph written before a tool shows once while the next one is being written`, async ({ page }) => {
    await openPane(page, pane, { steps: 2 })
    const seen = await watch(page, ALPHA)
    await work(page, { session: pane.session, text: ALPHA })
    await expect(lines(page, ALPHA)).toHaveCount(1)
    // 서버: 문단을 기록에 남기고 도구를 쓴다
    const steps = await viewport(page).getByRole('button', { name: /step \d+/ }).count()
    await work(page, { session: pane.session, say: ALPHA, steps: 1 })
    await expect(viewport(page).getByRole('button', { name: /step \d+/ })).toHaveCount(steps + 1)
    await work(page, { session: pane.session, text: BETA })
    // 흘러나오는 글에는 다음 문단만 있다
    await expect(viewport(page).getByText(BETA, { exact: true })).toBeVisible()
    await expect(lines(page, ALPHA)).toHaveCount(1)
    expect(await seen()).toEqual({ most: 1, fewest: 1 })
  })

  test(`${pane.name}: a paragraph whose end was all that streamed here shows once, from the record`, async ({ page }) => {
    await openPane(page, pane, { steps: 2 })
    const seen = await watch(page, TAIL)
    // 답 도중에 연 화면은 문단의 뒷부분만 받는다
    await work(page, { session: pane.session, text: TAIL })
    await expect(lines(page, TAIL)).toHaveCount(1)
    const steps = await viewport(page).getByRole('button', { name: /step \d+/ }).count()
    await work(page, { session: pane.session, say: `${ALPHA} It unloaded them by noon, ${TAIL}`, steps: 1 })
    await expect(viewport(page).getByRole('button', { name: /step \d+/ })).toHaveCount(steps + 1)
    await expect(viewport(page).getByText(`${ALPHA} It unloaded them by noon, ${TAIL}`, { exact: true })).toBeVisible()
    await work(page, { session: pane.session, text: BETA })
    await expect(viewport(page).getByText(BETA, { exact: true })).toBeVisible()
    await expect(lines(page, TAIL)).toHaveCount(1)
    expect(await seen()).toEqual({ most: 1, fewest: 1 })
  })
}
