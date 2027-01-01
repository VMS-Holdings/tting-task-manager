// 플러그인 · Marketplace: 숏폼 목록과 검색 · 필터 · 요청, 그림으로 이어지는 상세, 설치한 뒤의 온보딩.
import { expect, test, type Locator, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const screen = (page: Page, name: string) => page.locator(`[data-screen="${name}"]`)
const card = (page: Page, id: string) => page.locator(`[data-screen="plugins"] [data-plugin="${id}"]`)
const heads = (at: Locator) => at.locator('h3').allTextContents()
const drawn = (img: Locator) => expect.poll(() => img.evaluate((e: HTMLImageElement) => e.complete && e.naturalWidth > 0)).toBe(true)

for (const scheme of ['light', 'dark'] as const) {
  test(`plugin cards open with the first scene of the video, in light colors in the ${scheme} theme too`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto(`${APP}/#/plugins`)
    for (const [id, picture] of [['daily_article', 'list'], ['hello', 'greet']] as const) {
      const first = card(page, id).locator('[data-poster] img')
      await drawn(first)
      expect(decodeURIComponent((await first.getAttribute('src'))!)).toContain(`${id} · ${picture}-light`)
    }
    await expect(card(page, 'daily_article').locator('[data-poster]')).toContainText('The blogs you follow, read in a minute')
    // 긴 문구도 잘리지 않는다: 영상처럼 글자를 줄인다
    const line = card(page, 'daily_article').getByText('The blogs you follow, read in a minute')
    expect(await line.evaluate((e) => e.scrollHeight - e.clientHeight)).toBeLessThanOrEqual(1)
  })
}

const playing = (page: Page, id: string) => card(page, id).locator('video').evaluate((v: HTMLVideoElement) => !v.paused)

test('one video plays at a time: the first in view, or the one pointed at', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  await expect.poll(() => playing(page, 'daily_article')).toBe(true)
  await expect(card(page, 'hello').locator('video')).toHaveCount(0)
  await card(page, 'hello').hover()
  await expect.poll(() => playing(page, 'daily_article')).toBe(false)
  await expect.poll(() => card(page, 'daily_article').locator('video').evaluate((v: HTMLVideoElement) => v.currentTime)).toBe(0)
  await card(page, 'daily_article').hover()
  await expect.poll(() => playing(page, 'daily_article')).toBe(true)
})

test('with reduced motion a video plays only when pointed at', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto(`${APP}/#/plugins`)
  await expect(card(page, 'daily_article').locator('video')).toHaveClass(/opacity-100/)
  expect(await playing(page, 'daily_article')).toBe(false)
  await card(page, 'daily_article').hover()
  await expect.poll(() => playing(page, 'daily_article')).toBe(true)
})

const listed = (page: Page) => page.locator('[data-screen="plugins"] [data-plugin]')

test('plugins are found by words and narrowed by category, app and whether they are installed', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  const at = screen(page, 'plugins')
  await expect(listed(page)).toHaveCount(4)
  await at.getByRole('searchbox', { name: 'Search plugins…' }).fill('aisle')
  await expect(at.getByRole('heading', { name: '1 result for “aisle”' })).toBeVisible()
  await expect(listed(page)).toHaveCount(1)
  await at.getByRole('searchbox').fill('')

  await at.getByRole('button', { name: /^Hobbies/ }).click()
  await expect(listed(page)).toHaveCount(2)
  await at.getByRole('combobox', { name: 'Works in' }).click()
  await page.getByRole('option', { name: 'tting-os' }).click()
  await expect(listed(page)).toHaveCount(1)
  await expect(card(page, 'trip_planner')).toBeVisible()

  await at.getByRole('combobox', { name: 'Install status' }).click()
  await page.getByRole('option', { name: 'Installed', exact: true }).click()
  await expect(card(page, 'hello')).toBeVisible()
  await at.getByRole('searchbox').fill('grocery')
  await expect(at.getByText('No plugins match these filters')).toBeVisible()
  await expect(at.getByTestId('plugin-request')).toHaveCount(0)
  await at.getByRole('button', { name: 'Clear filters and show 1' }).click()
  await expect(card(page, 'grocery_list')).toBeVisible()
})

test('a search with no result goes on to a request, with what was searched already written', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  const at = screen(page, 'plugins')
  await at.getByRole('searchbox').fill('grocery delivery')
  await expect(at.getByRole('heading', { name: 'There is no “grocery delivery” plugin yet' })).toBeVisible()
  const want = at.getByLabel('Plugin you need')
  await expect(want).toHaveValue('grocery delivery')
  await expect(at.getByText('Similar plugins')).toBeVisible()
  await expect(listed(page)).toHaveCount(1)

  await at.getByRole('searchbox').fill('grocery delivery tracker')
  await expect(want).toHaveValue('grocery delivery tracker')
  await at.getByLabel('What you want to do (optional)').fill('See when each order comes')
  await at.getByRole('button', { name: 'Send request' }).click()
  await expect(at.getByTestId('plugin-request-sent')).toContainText('Your request for “grocery delivery tracker” was sent')
  await at.getByRole('button', { name: 'Request another plugin' }).click()
  await expect(want).toHaveValue('')
  await expect(at.getByRole('button', { name: 'Send request' })).toBeDisabled()
})

test('a request that could not be sent keeps what was written', async ({ page }) => {
  await page.goto(`${APP}/?seed=report-off#/plugins`)
  await screen(page, 'plugins').getByTestId('plugin-request-open').click()
  const dialog = page.getByRole('dialog', { name: 'Request a plugin' })
  await dialog.getByLabel('Plugin you need').fill('Car service log')
  await dialog.getByRole('button', { name: 'Send request' }).click()
  await expect(dialog.getByRole('alert')).toBeVisible()
  await expect(dialog.getByLabel('Plugin you need')).toHaveValue('Car service log')
})

test('every card says which apps the plugin works in', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  await expect(card(page, 'daily_article').getByTestId('plugin-apps')).toHaveText('tting-task-manager only')
  await expect(card(page, 'hello').getByTestId('plugin-apps')).toHaveText('tting-task-manager · tting-os')
  await card(page, 'daily_article').click()
  await expect(screen(page, 'plugins').getByText('Works in').first()).toBeVisible()
})

test('the product page opens with its video, which stops when pressed', async ({ page }) => {
  await page.goto(`${APP}/#/plugins?key=daily_article`)
  const video = page.getByTestId('plugin-media').locator('video')
  await expect(video).toHaveAttribute('src', /^blob:/)
  await expect.poll(() => video.evaluate((v: HTMLVideoElement) => !v.paused && v.muted && v.loop)).toBe(true)
  await page.getByRole('button', { name: 'Pause video' }).click()
  await expect(page.getByRole('button', { name: 'Play video' })).toBeVisible()
})

test('before installing, the page goes on in pictures from what it does to how it works', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  await card(page, 'daily_article').click()
  await expect(page).toHaveURL(/#\/plugins\?key=daily_article$/)
  const at = screen(page, 'plugins')
  await expect(at.getByRole('heading', { name: 'Daily Article' })).toBeVisible()
  await expect(at.getByRole('tab')).toHaveCount(0)
  expect(await heads(at)).toEqual(['The blogs you follow, read in a minute', 'How to use it', 'How it works', 'Information', 'More in this category'])
  const story = at.getByTestId('plugin-story')
  await expect(story.getByText(/^POINT \d\d$/)).toHaveText(['POINT 01', 'POINT 02', 'POINT 03', 'POINT 04', 'POINT 05', 'POINT 06'])
  await expect(card(page, 'trip_planner')).toBeVisible()

  await at.getByTestId('plugin-media').getByText('+6 more').click()
  const large = page.getByRole('dialog', { name: 'Video' })
  await drawn(large.locator('img'))
  await page.keyboard.press('ArrowLeft')
  await expect(page.getByRole('dialog', { name: 'Read', exact: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)

  await at.getByRole('button', { name: 'Plugins', exact: true }).click()
  await expect(page).toHaveURL(/#\/plugins$/)
})

test('the bar under the pictures follows, jumps to each part and brings the install button along', async ({ page }) => {
  await page.goto(`${APP}/#/plugins?key=daily_article`)
  const bar = screen(page, 'plugins').getByRole('navigation', { name: 'About this plugin' })
  await expect(bar.getByRole('button')).toHaveText(['Overview', 'How to use it', 'How it works', 'Information'])
  for (const name of ['How to use it', 'How it works', 'Information']) {
    await bar.getByRole('button', { name }).click()
    await expect(bar.locator('[aria-current]')).toHaveText(name)
    await expect(bar).toBeInViewport()
  }
  await bar.getByTestId('plugin-install').click()
  await expect(page.getByTestId('plugin-consent-accept')).toBeVisible()
})

test('going back to the list keeps the place and the search', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 500 })
  await page.goto(`${APP}/#/plugins`)
  const at = screen(page, 'plugins')
  const view = at.locator('[data-radix-scroll-area-viewport]').first()
  await at.getByRole('searchbox').fill('e')
  await expect(at.getByRole('heading', { name: /results for “e”/ })).toBeVisible()
  await view.evaluate((e) => e.scrollTo(0, 300))
  await expect.poll(() => view.evaluate((e) => e.scrollTop)).toBe(300)
  await listed(page).first().press('Enter')
  await at.getByRole('button', { name: 'Plugins', exact: true }).click()
  await expect(at.getByRole('searchbox')).toHaveValue('e')
  await expect.poll(() => view.evaluate((e) => e.scrollTop)).toBe(300)
})

test('installing from the list opens the onboarding, and it stays there', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  await card(page, 'daily_article').getByTestId('plugin-install').click()
  await page.getByTestId('plugin-consent-accept').click()
  await expect(page).toHaveURL(/#\/plugins\?key=daily_article$/)
  const at = screen(page, 'plugins')
  const onboarding = at.getByTestId('plugin-onboarding')
  await expect(onboarding.getByRole('listitem')).toHaveCount(3)
  await expect(onboarding.getByRole('listitem').first()).toContainText('Add a blog')
  await drawn(onboarding.locator('img').first())
  await expect(at.getByRole('tab')).toHaveText(['Onboarding', 'About', 'Changes', 'Settings'])

  await at.getByRole('tab', { name: 'About' }).click()
  expect(await heads(at)).toEqual(['The blogs you follow, read in a minute', 'How it works', "What's inside", 'Information'])

  await at.getByRole('button', { name: 'Plugins', exact: true }).click()
  await expect(card(page, 'daily_article').getByRole('switch')).toBeChecked()
  await card(page, 'daily_article').click()
  await expect(onboarding).toBeVisible()
  await at.getByRole('button', { name: 'Open', exact: true }).click()
  await expect(page).toHaveURL(/#\/plugin\?key=daily_article$/)
})

test('Marketplace items show their pictures, the price and how they work', async ({ page }) => {
  await page.goto(`${APP}/#/market`)
  const at = screen(page, 'market')
  await drawn(at.locator('[data-sku]').first().locator('img').first())
  await expect(at.locator('[data-sku]', { hasText: 'Competitor Price Watch' }).first()).toContainText('50% off')

  await at.locator('[data-sku]', { hasText: 'Weekly Release Briefing' }).first().click()
  await expect(at.getByRole('group', { name: 'Product images' }).getByRole('button', { name: /^\d$/ })).toHaveCount(3)
  expect((await heads(at)).slice(0, 1)).toEqual(['How it works'])
  await expect(at.getByText('2 more')).toBeVisible()
  await expect(at.getByText('Collect releases')).toBeVisible()
  await expect(at.getByText('About 1 min a run')).toBeVisible()

  await at.getByRole('button', { name: 'Marketplace', exact: true }).click()
  await at.locator('[data-sku]', { hasText: 'Year-End Tax Helper' }).first().click()
  await expect(at.getByRole('group', { name: 'Product images' }).getByRole('button', { name: 'View larger' })).toHaveCount(3)
  await expect(at.getByText('What should I do before December 31?')).toBeVisible()
})

test('an item without a picture shows its name instead', async ({ page }) => {
  await page.goto(`${APP}/#/market`)
  const at = screen(page, 'market')
  const tile = at.locator('[data-sku]', { hasText: 'Meeting Notes Formatter' }).first()
  await expect(tile.locator('img')).toHaveCount(0)
  await expect(tile.getByText('Meeting Notes Formatter')).toHaveCount(2)
  await tile.click()
  await expect(at.getByRole('heading', { name: 'Meeting Notes Formatter' }).first()).toBeVisible()
})

test('with automatic updates off, a new plugin version is told, shows every change since the version in use, and updates only when pressed', async ({ page }) => {
  await page.goto(`${APP}/?seed=plugin-update#/plugins`)
  const at = screen(page, 'plugins')
  await expect(card(page, 'daily_article').getByText('Update available')).toBeVisible()
  await expect(card(page, 'hello').getByText('Update available')).toHaveCount(0)

  await page.getByRole('button', { name: /^Notifications/ }).click()
  await page.getByText('Daily Article 0.3.2 is out. See what changed.').click()
  await expect(page).toHaveURL(/#\/plugins\?key=daily_article&tab=changes$/)
  await expect(at.getByRole('tab', { name: 'Changes' })).toHaveAttribute('aria-selected', 'true')
  await expect(at.getByText('Version 0.3.2 is out')).toBeVisible()
  const changes = at.getByTestId('plugin-changes')
  await expect(changes.getByRole('heading')).toHaveText(['0.4.0', '0.3.2', '0.3.1', '0.3.0', '0.2.2', '0.1.0'])
  const row = (v: string) => changes.locator(`[data-version="${v}"]`)
  for (const v of ['0.3.2', '0.3.1', '0.3.0']) await expect(row(v).getByText('New', { exact: true })).toBeVisible()
  await expect(row('0.4.0').getByText('Needs app 9.0.0+')).toBeVisible()
  await expect(row('0.4.0').getByText('New', { exact: true })).toHaveCount(0)
  await expect(row('0.2.2').getByText('In use')).toBeVisible()
  await expect(row('0.1.0')).toContainText('No changes were written for this version.')

  const update = at.getByTestId('plugin-update')
  await update.click()
  await expect(update).toHaveText('Retry')
  await expect(at.getByRole('alert')).toContainText('Could not update. Could not download')
  await expect(row('0.2.2').getByText('In use')).toBeVisible()

  await update.click()
  await page.getByTestId('plugin-consent-accept').click()
  await expect(update).toHaveCount(0)
  await expect(row('0.3.2').getByText('In use')).toBeVisible()
  await expect(changes.getByText('New', { exact: true })).toHaveCount(0)
})

test('plugins update on their own by default, and the person can turn it off', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  const at = screen(page, 'plugins')
  await at.getByTestId('plugin-source-settings').click()
  const auto = page.getByRole('switch', { name: 'Update plugins automatically' })
  await expect(auto).toBeChecked()
  await auto.click()
  await expect(auto).not.toBeChecked()
})

test('the update notice says how the new version comes in', async ({ page }) => {
  await page.goto(`${APP}/?seed=plugin-update#/plugins?key=daily_article`)
  const at = screen(page, 'plugins')
  const notice = at.getByRole('status').filter({ hasText: 'Version 0.3.2 is out' })
  await expect(notice).toContainText('The plugin stops for a moment while it updates.')

  const setAuto = async (on: boolean) => {
    await page.goto(`${APP}/?seed=plugin-update#/plugins`)
    await at.getByTestId('plugin-source-settings').click()
    await page.getByRole('switch', { name: 'Update plugins automatically' }).setChecked(on)
    await page.keyboard.press('Escape')
    await card(page, 'daily_article').click()
  }
  await setAuto(true)
  await expect(notice).toContainText('It updates on its own when the plugin is not in use.')

  const update = at.getByTestId('plugin-update')
  await update.click()
  await expect(update).toHaveText('Retry')
  await update.click()
  await expect(page.getByTestId('plugin-consent-accept')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(notice).toContainText('It asks for more permissions, so it was not updated automatically.')
})

test('the changes open from the update notice on the plugin page, and an installed plugin always has them', async ({ page }) => {
  await page.goto(`${APP}/?seed=plugin-update#/plugins?key=daily_article`)
  const at = screen(page, 'plugins')
  await expect(at.getByTestId('plugin-onboarding')).toBeVisible()
  const see = at.getByRole('status').getByRole('button', { name: 'Changes' })
  await see.click()
  await expect(at.getByTestId('plugin-changes')).toBeVisible()
  await expect(see).toHaveCount(0)

  await page.goto(`${APP}/?seed=plugin-update#/plugins?key=hello&tab=changes`)
  await expect(at.getByTestId('plugin-changes').getByRole('heading')).toHaveText(['0.1.1', '0.1.0'])
  await expect(at.getByTestId('plugin-update')).toHaveCount(0)
})
