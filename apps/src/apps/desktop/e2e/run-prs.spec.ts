// Run 카드의 PR 상태와 「Done」 묶음 안 순서: 할 일을 열면 PR 상태를 읽고, 머지되지 않은 PR 이 있는 Run 이 머지된 것보다 위에 온다 (#344)
import { expect, test, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813/?seed=prs'
const ASK = 'http://127.0.0.1:4813/?seed=pr-ask#/rooms?task=%23T1004'
const cards = (page: Page) => page.getByTestId('run-card')
const badges = (page: Page, title: string) => cards(page).filter({ hasText: title }).getByTestId('pr-badge')

const TERRAFORM = 'Move the retention setting to Terraform'
const LIFECYCLE = 'Switch the lifecycle rule to 180 days'
const ALARM = 'Add the cost alarm'
const COMPRESS = 'Try compressing old logs instead'
const POLICY = 'Document the retention policy'

test.beforeEach(async ({ page }) => page.setViewportSize({ width: 1440, height: 900 }))

test('opening a task reads its PR states; Runs with an unmerged PR come first among the finished ones', async ({ page }) => {
  await page.goto(`${APP}#/rooms?task=%23T1004`)
  // 머지된 Run 이 가장 최근에 바뀌었지만, Draft · 열림 PR 이 있는 Run 이 그 위다. 그 안에서는 마지막으로 바뀐 순이다
  await expect(cards(page)).toHaveCount(5)
  await expect(badges(page, ALARM)).toHaveText('PR #51 · Open')
  const order = await cards(page).evaluateAll((els) => els.map((el) => el.querySelector('.line-clamp-2')?.textContent))
  expect(order).toEqual([LIFECYCLE, ALARM, TERRAFORM, POLICY, COMPRESS])

  // 한 Run 이 낸 PR 은 모두 보인다
  await expect(badges(page, LIFECYCLE)).toHaveText(['PR #272 · Merged', 'PR #273 · Draft'])
  await expect(badges(page, TERRAFORM)).toHaveText('PR #49 · Merged')
  await expect(badges(page, COMPRESS)).toHaveText('PR #52 · Closed')
  // 읽지 못한 PR 은 상태 없이 번호만 보인다
  await expect(badges(page, POLICY)).toHaveText('PR #53')

  // Run 을 열면 PR 주소마다 상태가 붙는다
  await cards(page).filter({ hasText: LIFECYCLE }).click()
  const rows = page.getByTestId('run-pr')
  await expect(rows).toHaveCount(2)
  await expect(rows.nth(0)).toContainText('https://github.com/acme/infra/pull/272')
  await expect(rows.nth(0).getByTestId('pr-badge')).toHaveText('Merged')
  await expect(rows.nth(1)).toContainText('https://github.com/acme/infra/pull/273')
  await expect(rows.nth(1).getByTestId('pr-badge')).toHaveText('Draft')
})

// #441: PR 을 열 GitHub 계정이 없는 저장소
test('a repository no account can open a PR in is told before the Run starts', async ({ page }) => {
  await page.goto(ASK)
  await expect(page.getByTestId('pr-closed').first()).toHaveText('No account to open PRs')
  await page.getByTestId('pr-closed').first().click()
  await expect(page).toHaveURL(/#\/settings\?tab=connections/)
})

test('the user opens the PR on GitHub with the title and body filled in, and it is attached on return', async ({ page, context }) => {
  await context.route('https://github.com/**', (r) => r.fulfill({ contentType: 'text/html', body: 'GitHub' }))
  await page.goto(ASK)
  const card = cards(page).filter({ hasText: 'Keep impression logs' })
  await expect(card.getByTestId('pr-ask-badge')).toHaveText('Open the pull request')
  await card.click()
  const ask = page.getByTestId('pr-ask')
  await expect(ask).toContainText('acme/ads-billing')
  const [github] = await Promise.all([context.waitForEvent('page'), ask.getByRole('button', { name: 'Open PR' }).click()])
  await expect(github).toHaveURL(/^https:\/\/github\.com\/acme\/ads-billing\/compare\/main\.\.\.feat\/log-retention\?quick_pull=1&title=Keep%20impression/)
  await github.close()

  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect(ask).toHaveCount(0)
  await expect(page.getByTestId('run-pr')).toContainText('https://github.com/acme/ads-billing/pull/61')
})

test('a PR the user opened is attached by its address, also to a Run that finished without one', async ({ page }) => {
  await page.goto(ASK)
  await cards(page).filter({ hasText: 'Add the cost alarm' }).click()
  await page.getByRole('button', { name: 'Attach a PR you opened' }).click()
  const address = page.getByRole('textbox', { name: 'PR address' })
  const attach = page.getByRole('button', { name: 'Attach', exact: true })
  await address.fill('https://github.com/acme/ads-billing/issues/9')
  await expect(attach).toBeDisabled()
  await address.fill('https://github.com/acme/ads-billing/pull/70/files')
  await attach.click()
  await expect(page.getByTestId('run-pr')).toContainText('https://github.com/acme/ads-billing/pull/70')
  await expect(page.getByRole('button', { name: 'Attach a PR you opened' })).toHaveCount(0)
})
