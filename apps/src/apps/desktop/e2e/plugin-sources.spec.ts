// 공식 저장소 밖의 플러그인: 저장소 등록 · 설치 · 지우기, 파일에서 설치. 플러그인 화면과 설정에서 같은 일을 한다.
import { expect, test, type Locator, type Page } from '@playwright/test'

const APP = 'http://127.0.0.1:4813'
const REPO = 'acme/team-plugins'
const screen = (page: Page, name: string) => page.locator(`[data-screen="${name}"]`)

async function add(at: Locator, address: string) {
  await at.getByRole('textbox', { name: 'GitHub repository' }).fill(address)
  await at.getByRole('button', { name: 'Add', exact: true }).click()
}

async function fromFile(at: Locator, path: string) {
  await at.getByRole('textbox', { name: 'Full path to the file or folder' }).fill(path)
  await at.getByTestId('plugin-from-file').getByRole('button', { name: 'Install' }).click()
}

test('a repository is added on the Plugins screen and its plugin is installed from there', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  const at = screen(page, 'plugins')
  await at.getByTestId('plugin-add').click()
  const dialog = page.getByTestId('plugin-add-dialog')
  await expect(dialog.locator('[data-source]')).toHaveCount(1)
  await expect(dialog.locator('[data-source]')).toContainText('Official')

  await add(dialog, 'acme')
  await expect(dialog.getByRole('alert')).toContainText('That is not a GitHub repository address.')
  await add(dialog, `https://github.com/${REPO}`)
  const source = dialog.locator(`[data-source="${REPO}"]`)
  await expect(source).toContainText('Private')
  await expect(source).toContainText('2 plugins')
  await expect(dialog.getByRole('alert')).toHaveCount(0)
  await expect(source.locator('[data-plugin="release_desk@acme/team-plugins"]').getByTestId('plugin-install')).toBeDisabled()

  await source.locator('[data-plugin="standup@acme/team-plugins"]').getByTestId('plugin-install').click()
  const consent = page.getByRole('dialog', { name: 'Allow Standup 1.2.0?' })
  await expect(consent.getByRole('status')).toContainText(`This plugin comes from ${REPO}`)
  await consent.getByTestId('plugin-consent-accept').click()
  await expect(page).toHaveURL(/#\/plugins\?key=standup$/)
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(at.getByRole('heading', { name: 'Standup' })).toBeVisible()
  await expect(at.getByText(REPO).first()).toBeVisible()

  await at.getByRole('button', { name: 'Plugins', exact: true }).click()
  await expect(at.locator('[data-plugin="standup"]')).toContainText(REPO)
})

test('a repository is managed in Settings, and what was installed from it stays', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=plugins`)
  const at = screen(page, 'settings')
  await expect(at.getByRole('heading', { name: 'Plugins', level: 1 })).toBeVisible()
  await add(at, 'acme/secret')
  await expect(at.getByRole('alert')).toContainText('Could not open acme/secret.')
  await expect(at.getByRole('button', { name: 'Connect a GitHub account' })).toBeVisible()

  await add(at, REPO)
  const source = at.locator(`[data-source="${REPO}"]`)
  await source.getByTestId('plugin-install').first().click()
  await page.getByTestId('plugin-consent-accept').click()
  await expect(page).toHaveURL(/#\/plugins\?key=standup$/)

  await page.goto(`${APP}/#/settings?tab=plugins`)
  await expect(source.getByText('Installed')).toBeVisible()
  await source.getByRole('button', { name: `Remove ${REPO}` }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Remove repository' }).click()
  await expect(source).toHaveCount(0)
  await page.goto(`${APP}/#/plugins`)
  await expect(screen(page, 'plugins').locator('[data-plugin="standup"]')).toBeVisible()
  await expect(screen(page, 'plugins').locator('[data-plugin^="release_desk"]')).toHaveCount(0)
})

test('a file with several plugins asks which one, and a file has no changes to show', async ({ page }) => {
  await page.goto(`${APP}/#/settings?tab=plugins`)
  await fromFile(screen(page, 'settings'), '/Users/alex/Downloads/pack.zip')
  await page.getByTestId('plugin-choices').getByRole('button', { name: /Timer/ }).click()
  const consent = page.getByRole('dialog', { name: 'Allow Timer 0.1.0?' })
  await expect(consent).toContainText('This plugin comes from pack.zip')
  await consent.getByTestId('plugin-consent-accept').click()
  await expect(page).toHaveURL(/#\/plugins\?key=timer$/)
  const at = screen(page, 'plugins')
  await expect(at.getByRole('tab', { name: 'About' })).toBeVisible()
  await expect(at.getByRole('tab', { name: 'Changes' })).toHaveCount(0)
  await expect(at.getByText('Installed from')).toBeVisible()
})

test('the list is narrowed to one category, and a search that leaves the category empty shows everything again', async ({ page }) => {
  await page.goto(`${APP}/#/plugins`)
  const at = screen(page, 'plugins')
  const cards = at.locator('[data-plugin]')
  const chips = at.getByRole('group', { name: 'Category' }).getByRole('button')
  await expect(chips).toHaveText([/^Family & home\s*1$/, /^Hobbies & leisure\s*2$/, /^Any industry\s*1$/])
  await chips.first().click()
  await expect(chips.first()).toHaveAttribute('aria-pressed', 'true')
  await expect(cards).toHaveCount(1)
  await expect(cards).toHaveAttribute('data-plugin', 'grocery_list')
  await at.getByRole('searchbox', { name: 'Search plugins' }).fill('hello')
  await expect(cards).toHaveAttribute('data-plugin', 'hello')
  await expect(chips).toHaveCount(0)
  await at.getByRole('searchbox', { name: 'Search plugins' }).fill('')
  await chips.first().click()
  await expect(cards).toHaveCount(4)
})
