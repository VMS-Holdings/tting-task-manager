// 글을 클립보드로 옮기고 토스트로 알린다
import { slackHtml, slackPlain, toast } from '@tting-task-manager/ui'
import { t } from '../i18n'

export async function copyText(text: string, done: { label?: string; description?: string } = {}): Promise<void> {
  await copy(() => navigator.clipboard.writeText(text), done)
}

/** Slack 글을 서식 있는 글과 일반 글 두 가지로 옮긴다 */
export async function copyForSlack(text: string): Promise<void> {
  const plain = slackPlain(text)
  await copy(async () => {
    try {
      const blob = (type: string, body: string) => new Blob([body], { type })
      await navigator.clipboard.write([new ClipboardItem({ 'text/html': blob('text/html', slackHtml(text)), 'text/plain': blob('text/plain', plain) })])
    } catch {
      await navigator.clipboard.writeText(plain)
    }
  })
}

async function copy(write: () => Promise<void>, done: { label?: string; description?: string } = {}): Promise<void> {
  try {
    await write()
    toast(done.label ?? t('common.copied'), { level: 'ok', description: done.description })
  } catch {
    toast(t('common.copy_failed'), { level: 'error' })
  }
}
