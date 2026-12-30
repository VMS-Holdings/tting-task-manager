// tting-task-manager 팀에 보내는 의견에 화면 그림이 있을 때: 그림마다 가리거나 빼고, 여기 보이는 그대로 보낸다.
// 보이는 그림이 곧 나가는 그림이다(가릴 때마다 다시 만든 JPEG). 보내지 못하면 가린 그림을 둔 채 다시 보낼 수 있다.
import { Button, Dialog, DialogContent, ErrorLine, IconButton, MarkSurface, type Rect, SkeletonList, toast } from '@tting-task-manager/ui'
import { X } from 'lucide-react'
import * as React from 'react'
import { call, errorText } from '../../api'
import type { OutputRow, Picture } from '../../api-types'
import { tKey, useT } from '../../i18n'
import { limitFor, redact } from '../../parts/redact'
import { act, useLatest } from '../../shell/data'

interface Shot {
  id: string
  name: string
  url: string | null
  covers: Rect[]
  /** 지금 가린 대로 만든 그림. 만드는 중이면 없다 */
  out: Picture | null
  broken: boolean
}

const shotsOf = (row: OutputRow): Shot[] =>
  ((row.payload.files as { id: string; name: string }[] | undefined) ?? []).map((f) => ({ id: f.id, name: f.name, url: null, covers: [], out: null, broken: false }))

function useShots(row: OutputRow | null) {
  const [shots, setShots] = React.useState<Shot[]>([])
  const limit = React.useRef(0)
  /** 그림마다 마지막으로 시킨 일. 늦게 끝난 앞의 것은 버린다 */
  const turn = React.useRef(new Map<string, number>())
  const put = (id: string, patch: Partial<Shot>) => setShots((all) => all.map((s) => (s.id === id ? { ...s, ...patch } : s)))
  const draw = async (id: string, url: string, covers: Rect[]) => {
    const my = (turn.current.get(id) ?? 0) + 1
    turn.current.set(id, my)
    put(id, { url, covers, out: null })
    const made = await redact(url, covers, limit.current).then(
      (out) => ({ out }),
      () => ({ broken: true }),
    )
    if (turn.current.get(id) === my) put(id, made)
  }
  React.useEffect(() => {
    if (!row) return
    const first = shotsOf(row)
    limit.current = limitFor(first.length)
    setShots(first)
    for (const s of first)
      call('files.image', { id: s.id }).then(
        (r) => draw(s.id, r.url, []),
        () => put(s.id, { broken: true }),
      )
  }, [row?.id])
  return {
    shots,
    cover: (s: Shot, covers: Rect[]) => s.url && void draw(s.id, s.url, covers),
    drop: (id: string) => setShots((all) => all.filter((s) => s.id !== id)),
  }
}

export function ReportDialog({ id, onClose }: { id: string; onClose: () => void }) {
  const t = useT()
  const held = useLatest('outputs.list', { state: 'held', limit: 500 }, { scopes: ['outputs'] })
  const found = held.data?.items.find((r) => r.id === id)
  // 보내는 동안에는 목록에서 빠진다
  const [row, setRow] = React.useState<OutputRow | null>(null)
  React.useEffect(() => {
    if (found) setRow((r) => r ?? found)
  }, [found])
  const { shots, cover, drop } = useShots(row)
  const [busy, setBusy] = React.useState(false)
  const [failed, setFailed] = React.useState<string | null>(null)
  // 다른 곳에서 이미 보냈거나 지웠다
  const gone = !!held.data && !found && !busy && !failed
  React.useEffect(() => {
    if (gone) onClose()
  }, [gone, onClose])

  const ready = !!row && !busy && shots.every((s) => s.out || s.broken)
  const send = async () => {
    const images = shots.flatMap((s) => (s.out ? [s.out] : []))
    setBusy(true)
    setFailed(null)
    try {
      const r = await call('outputs.release', { id, images })
      if ((r.images ?? 0) < images.length) toast(t('today.turn_report_partly'), { level: 'warn' })
      onClose()
    } catch (e) {
      setFailed(errorText(e))
      setBusy(false)
    }
  }
  const remove = async () => {
    setBusy(true)
    const r = await act('outputs.cancel', { id })
    setBusy(false)
    if (r !== undefined) onClose()
  }
  const before = row?.result?.error
  const error = failed ?? (before && !busy ? (before.key ? tKey(before.key, before.vars) : before.message) : null)
  const text = (k: 'title' | 'body') => String(row?.payload[k] ?? '')
  return (
    <Dialog open={!gone} onOpenChange={(o) => !o && !busy && onClose()}>
      <DialogContent
        width="lg"
        title={t('today.turn_report_title')}
        description={shots.length ? t('today.turn_report_hint') : undefined}
        closeLabel={t('common.close')}
        data-testid="waiting-report"
        footer={
          <>
            <Button variant="ghost" className="mr-auto" disabled={busy || !row} onClick={() => void remove()}>
              {t('common.delete')}
            </Button>
            <Button disabled={busy} onClick={onClose}>
              {t('common.cancel')}
            </Button>
            <Button variant="primary" disabled={!ready} onClick={() => void send()}>
              {t('mail.send')}
            </Button>
          </>
        }
      >
        {held.error && !row ? <ErrorLine onRetry={held.reload} retryLabel={t('common.retry')}>{t('common.load_failed')}</ErrorLine> : null}
        {!row && !held.error ? <SkeletonList rows={4} /> : null}
        {row ? (
          <div className="flex flex-col gap-3 text-sub">
            {error ? <ErrorLine>{error}</ErrorLine> : null}
            <div className="flex flex-col gap-1.5 select-text">
              <p className="font-semibold break-words">{text('title')}</p>
              <p className="max-h-48 overflow-auto break-words whitespace-pre-wrap">{text('body')}</p>
            </div>
            {shots.map((s) => (
              <figure key={s.id} className="flex flex-col gap-1.5" data-testid="report-picture">
                <figcaption className="flex items-center gap-2 text-meta text-ink2">
                  <span className="min-w-0 flex-1 truncate">{s.name}</span>
                  <IconButton size="sm" label={t('mail.detach', { name: s.name })} disabled={busy} onClick={() => drop(s.id)}>
                    <X />
                  </IconButton>
                </figcaption>
                {s.broken ? (
                  <p className="text-meta text-ink2">{t('today.turn_report_unreadable')}</p>
                ) : s.url ? (
                  <MarkSurface
                    className="w-fit self-center border border-line bg-paper"
                    mode={busy ? null : 'rect'}
                    marks={s.covers.map((rect, n) => ({
                      key: `${n}`,
                      label: '×',
                      kind: 'rect',
                      rect,
                      tone: 'sent',
                      title: t('today.turn_report_uncover'),
                      onClick: busy ? undefined : () => cover(s, s.covers.filter((_, k) => k !== n)),
                    }))}
                    onRect={(rect) => cover(s, [...s.covers, rect])}
                  >
                    <Shown shot={s} />
                  </MarkSurface>
                ) : (
                  <SkeletonList rows={3} />
                )}
              </figure>
            ))}
          </div>
        ) : null}
      </DialogContent>
    </Dialog>
  )
}

/** 나갈 그림을 그대로 보인다. 다시 만드는 잠깐은 앞의 것을 둔다 */
function Shown({ shot: s }: { shot: Shot }) {
  const last = React.useRef(s.url!)
  if (s.out) last.current = `data:${s.out.mime};base64,${s.out.data}`
  return <img src={last.current} alt={s.name} draggable={false} className="block max-h-[52vh] max-w-full select-none" data-ready={s.out ? '' : undefined} />
}
