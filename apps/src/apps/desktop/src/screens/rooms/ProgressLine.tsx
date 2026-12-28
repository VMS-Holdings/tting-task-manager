// 답이 끝날 때까지 대화 끝에 남는 줄: 지금 단계 · 지난 시간 · 단계 수
import { Dot, Spinner } from '@tting-task-manager/ui'
import * as React from 'react'
import type { Approval, Message } from '../../api-types'
import { useT } from '../../i18n'
import { clock, progressOf } from './progress'

const TICK_MS = 1000

function Elapsed({ since }: { since: number }) {
  const [now, setNow] = React.useState(Date.now)
  React.useEffect(() => {
    const h = setTimeout(() => setNow(Date.now()), TICK_MS - (Math.max(0, Date.now() - since) % TICK_MS))
    return () => clearTimeout(h)
  }, [since, now])
  return <span data-testid="chat-elapsed">{clock(now - since)}</span>
}

export function ProgressLine({ messages, since, live, approvals }: { messages: Message[]; since: number | null; live: string; approvals: Approval[] }) {
  const t = useT()
  const p = React.useMemo(() => progressOf({ messages, since, live, approvals }), [messages, since, live, approvals])
  const label = p.stage === 'approval' ? t('chat.progress_approval') : p.stage === 'tool' ? t('chat.progress_tool', { tool: p.tool.name }) : t(p.stage === 'writing' ? 'chat.progress_writing' : 'chat.thinking')
  return (
    <div data-testid="chat-progress" data-stage={p.stage} className="flex h-9 max-w-full min-w-0 items-center gap-2 self-start rounded-lg border border-line bg-panel px-3 text-sub text-ink">
      {p.stage === 'approval' ? <Dot tone="accent" pulse /> : <Spinner className="size-3.5" label={label} />}
      <span className="shrink-0 font-medium">{label}</span>
      {p.stage === 'tool' && p.tool.summary ? <span className="min-w-0 truncate text-ink2">{p.tool.summary}</span> : null}
      <span className="flex shrink-0 items-center gap-1.5 text-meta text-ink2 tabular-nums">
        {since === null ? null : <Elapsed since={since} />}
        {p.steps ? <span>{t('chat.progress_steps', { n: p.steps })}</span> : null}
      </span>
    </div>
  )
}

/** 답이 끝난 뒤 줄이 있던 자리: 비워 두지 않으면 읽던 답이 그만큼 내려앉는다 */
export const ProgressGap = () => <div aria-hidden className="h-9" />
