// 고정 자료의 대화를 이어 쓰는 시험이 함께 쓰는 것 (`src/fixtures/chat-data.ts` 의 `Work`)
import { expect, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4803'

/** `said` 는 그 대화에 이미 있는 말 */
export const PANES = [
  { name: 'Run', url: '#/rooms?task=%23T1001&run=R4001', session: 'S3101', said: 'Plan: review existing query' },
  { name: 'task chat', url: '#/rooms?task=%23T1001', session: 'S3001', said: 'Can you also do the weekly rollup?' },
  { name: 'general chat', url: '#/chats?session=S3003', session: 'S3003', said: 'How do I exclude duplicate impressions?' },
]
export type Pane = (typeof PANES)[number]

export const work = (page: Page, detail: { session: string; steps?: number; answers?: number; text?: string; say?: string }) =>
  page.evaluate((d) => void window.dispatchEvent(new CustomEvent('tting-task-manager-fixture:work', { detail: d })), detail)

export const viewport = (page: Page) => page.locator('[data-radix-scroll-area-viewport]').filter({ has: page.getByRole('button', { name: /step \d+/ }) }).last()

/** 대화를 열고 줄을 더한다. 고정 자료는 첫 RPC 때 불러오므로, 그 대화의 말이 보인 뒤에 보내야 받는다 */
export async function openPane(page: Page, pane: Pane, lines: { steps: number; answers?: number }) {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${APP}/${pane.url}`)
  await expect(page.locator('[data-radix-scroll-area-viewport]').getByText(pane.said)).toBeVisible()
  await work(page, { session: pane.session, ...lines })
  await expect(viewport(page)).toBeVisible()
}
