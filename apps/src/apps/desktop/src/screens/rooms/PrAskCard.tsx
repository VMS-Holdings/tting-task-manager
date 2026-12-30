// 앱이 열지 못한 PR: 사용자가 GitHub 에서 열면 앱이 찾아 붙인다. 찾지 못하면 주소를 붙여 넣는다
import { Button, Input, toast } from '@tting-task-manager/ui'
import { GitPullRequestArrow } from 'lucide-react'
import * as React from 'react'
import { openUrl } from '../../api'
import type { PrAsk, Run } from '../../api-types'
import { useT } from '../../i18n'
import { copyText } from '../../shell/clipboard'
import { useAct } from '../../shell/data'
import { newPr, prUrlIn } from './prs'

export function PrAskCard({ run, ask }: { run: Run; ask: PrAsk }) {
  const t = useT()
  const open = async () => {
    const { url, body } = newPr(ask)
    if (body) await copyText(body, { label: t('chat.pr_body_copied'), description: t('chat.pr_body_copied_hint') })
    await openUrl(url)
  }
  return (
    <section data-testid="pr-ask" aria-label={t('chat.pr_ask_title')} className="flex flex-col gap-2 rounded-md border border-line bg-bg px-3 py-2">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
        <div className="min-w-48 flex-1">
          <div className="text-sub font-semibold">{t('chat.pr_ask_title')}</div>
          <p className="text-meta text-ink2">{t('chat.pr_ask_body', { repo: ask.repo, branch: ask.branch })}</p>
        </div>
        <Button size="sm" variant="primary" onClick={() => void open()}>
          <GitPullRequestArrow />
          {t('chat.pr_open_now')}
        </Button>
      </div>
      <AddPr run={run.id} hint={t('chat.pr_ask_found')} />
    </section>
  )
}

/** 직접 연 PR 의 주소를 Run 에 붙이는 칸 */
export function AddPr({ run, hint }: { run: string; hint?: string }) {
  const t = useT()
  const act = useAct()
  const [text, setText] = React.useState('')
  const [busy, setBusy] = React.useState(false)
  const url = prUrlIn(text)
  const add = async () => {
    if (!url || busy) return
    setBusy(true)
    const ok = await act('runs.add_pr', { run, pr_url: url })
    setBusy(false)
    if (!ok) return
    setText('')
    toast(t('chat.pr_added'), { level: 'ok' })
  }
  return (
    <div className="flex flex-col gap-1">
      <div className="flex gap-1.5">
        <Input
          size="sm"
          value={text}
          aria-label={t('chat.pr_address')}
          placeholder={t('chat.pr_address')}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.nativeEvent.isComposing) void add()
          }}
        />
        <Button size="sm" disabled={!url || busy} onClick={() => void add()}>
          {t('chat.pr_add')}
        </Button>
      </div>
      {hint ? <p className="text-meta text-ink2">{hint}</p> : null}
    </div>
  )
}

/** PR 없이 끝난 Run 의 PR 줄: 누르면 주소 칸이 나온다 */
export function AddPrLater({ run }: { run: string }) {
  const t = useT()
  const [open, setOpen] = React.useState(false)
  if (open) return <AddPr run={run} />
  return (
    <Button variant="link" size="sm" onClick={() => setOpen(true)}>
      {t('chat.pr_add_mine')}
    </Button>
  )
}
