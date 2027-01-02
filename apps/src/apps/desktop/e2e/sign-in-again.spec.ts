// CLI 의 로그인이 만료됐을 때: 영어 오류 대신 까닭과 「다시 로그인」을 보이고, 로그인하면 멈춘 대화와 Run 이 이어진다
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const RAW = 'Failed to authenticate'
const expired = (page: Page, screen: string) => page.locator(`[data-screen="${screen}"]`).getByRole('status').filter({ hasText: 'Your Claude Code sign-in expired' })
const visit = (page: Page, hash: string) => page.evaluate((h) => void (location.hash = `#/${h}`), hash)

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
})

test('signing in again from the conversation answers it, and the stopped run goes on', async ({ page }) => {
  await page.goto(`${APP}/?seed=expired#/chats?session=S3801`)
  const chat = page.locator('[data-screen="chats"]')
  const card = expired(page, 'chats')
  await expect(card).toHaveCount(1)
  await expect(chat.getByText('No answer: the Claude Code sign-in had expired')).toHaveCount(1)
  await expect(chat).not.toContainText(RAW)

  await card.getByRole('button', { name: 'Sign in again' }).click()
  await expect(card).toContainText('Waiting for you to sign in with your browser')
  await expect(card.getByRole('button', { name: 'Cancel' })).toBeVisible()
  await expect(card).toHaveCount(0)
  await expect(chat).toContainText('Picked up the answer that was cut off')
  await expect(chat).toContainText('up 4% from the week before')

  await visit(page, 'rooms?task=%23T1006&run=R4004')
  const room = page.locator('[data-screen="rooms"]')
  await expect(room.getByText('Working', { exact: true }).first()).toBeVisible()
  await expect(expired(page, 'rooms')).toHaveCount(0)
})

test('a stopped run says why and signs in from its card, which can be cancelled and closed', async ({ page }) => {
  await page.goto(`${APP}/?seed=expired#/rooms?task=%23T1006&run=R4004`)
  const room = page.locator('[data-screen="rooms"]')
  const card = expired(page, 'rooms')
  await expect(card).toHaveCount(1)
  await expect(room.getByRole('alert')).toHaveCount(0)
  await expect(room).not.toContainText(RAW)
  await card.getByRole('button', { name: 'Sign in again' }).click()
  await card.getByRole('button', { name: 'Cancel' }).click()
  await expect(card.getByRole('button', { name: 'Sign in again' })).toBeVisible()
  await card.getByRole('button', { name: 'Close' }).click()
  await expect(card).toHaveCount(0)
  await expect(room.getByRole('button', { name: 'Restart' })).toBeVisible()
})

test('settings and the work list say the sign-in expired', async ({ page }) => {
  // 멈춘 Run 은 몇 시간 전 것이다: 새벽에 돌리면 어제 것이 되어 오늘 목록에서 빠진다
  await page.clock.setFixedTime(new Date('2026-12-30T15:00:00'))
  await page.goto(`${APP}/?seed=expired#/work`)
  const work = page.locator('[data-screen="work"]')
  await expect(work).toContainText('Your Claude Code sign-in expired')
  await expect(work).not.toContainText(RAW)
  await visit(page, 'settings?tab=models')
  const row = page.locator('[data-account="alex@acme.example"]').first()
  await expect(row).toContainText('Sign-in expired')
  await row.getByRole('button', { name: 'Sign in again' }).click()
  await expect(row).not.toContainText('Sign-in expired')
})
