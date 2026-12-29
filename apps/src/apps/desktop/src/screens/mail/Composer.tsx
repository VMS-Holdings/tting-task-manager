// 메일 쓰기 · 초안 확인. 보내기를 누르면 화면에 보이는 그대로(revision)만 나간다.
import { Button, cn, ErrorLine, Field, FileChip, IconButton, Input, PaneHead, ScrollArea, Select, Sheet, SheetContent, Textarea, toast } from '@tting-task-manager/ui'
import { ArrowLeft, Paperclip, Send, Trash2 } from 'lucide-react'
import * as React from 'react'
import type { MailAccount, MailFile, MailMessage, MailRow } from '../../api-types'
import { t as tt, tKey, useT } from '../../i18n'
import { fileKind, fileSize } from '../../parts/files'
import { act } from '../../shell/data'
import { addressLine, splitAddresses } from './address'
import { answerTo, forwardOf, prefixed, quoteOf } from './model'

const ADDRESS_EXAMPLE = 'name@example.com'

/** 받은 메일에 잇는 답장 · 전달 */
export interface Answer {
  mail: MailMessage
  how: 'reply' | 'reply_all' | 'forward'
  /** 인용할 글 */
  text: string
  /** 전달할 첨부 */
  files: MailFile[]
  /** 원문을 받지 못해 모아 둔 글만 있다 */
  partial?: boolean
  /** 보내는 연결의 이름 */
  connection?: string
}

/** row: 있는 초안, answer: 받은 메일에 잇는 메일. 둘 다 없으면 새 메일 */
export interface Compose {
  row?: MailRow
  answer?: Answer
  to?: string
  /** 새 메일을 보낼 연결의 이름. 그 연결로 보낼 수 없으면 첫 연결 */
  from?: string
}

interface Form {
  account: string
  to: string
  cc: string
  bcc: string
  subject: string
  body: string
}

const fromRow = (r: MailRow): Form => ({ account: r.account, to: addressLine(r.to), cc: addressLine(r.cc), bcc: addressLine(r.bcc), subject: r.subject, body: r.body })

function start({ row, answer, to, from }: Compose, senders: MailAccount[]): Form {
  if (row) return fromRow(row)
  const on = senders.filter((a) => a.write)
  const own = on.find((a) => a.name === answer?.connection)
  const blank = { account: (on.find((a) => a.name === from) ?? on[0])?.account ?? '', to: to ?? '', cc: '', bcc: '', subject: '', body: '' }
  if (!answer) return blank
  const title = answer.mail.title ?? ''
  if (answer.how === 'forward') return { ...blank, account: own?.account ?? blank.account, subject: prefixed('Fwd', title) }
  const people = answerTo(answer.mail, answer.how === 'reply_all', [own?.from?.email])
  return { ...blank, account: own?.account ?? '', to: addressLine(people.to), cc: addressLine(people.cc), subject: prefixed('Re', title) }
}

/** 보낼 때 본문 아래에 붙는 이전 메일 */
function quoteFor(a?: Answer): string {
  if (!a) return ''
  if (a.how === 'forward') return forwardOf(a.mail, a.text, { from: tt('mail.from'), date: tt('mail.date'), subject: tt('mail.subject'), to: tt('mail.to') })
  return a.text.trim() ? quoteOf(a.mail, a.text, (who, at) => tt('mail.wrote', { who, at })) : ''
}

const joined = (body: string, quote: string): string => (quote ? `${body.trimEnd()}\n\n${quote}` : body)
const base64 = (f: File): Promise<string> =>
  new Promise((ok, no) => {
    const r = new FileReader()
    r.onload = () => ok(String(r.result).replace(/^[^,]*,/, ''))
    r.onerror = () => no(r.error ?? new Error(f.name))
    r.readAsDataURL(f)
  })

/** `inline` 이면 메일을 읽는 칸에, 아니면 오른쪽 시트에 그린다 */
export function Composer({ target, senders, inline, onBack, onClose }: { target: Compose; senders: MailAccount[]; inline?: boolean; onBack?: () => void; onClose: () => void }) {
  const t = useT()
  const { answer } = target
  const [row, setRow] = React.useState(target.row)
  const [form, setForm] = React.useState(() => start(target, senders))
  const [quote, setQuote] = React.useState(() => quoteFor(answer))
  const [carry, setCarry] = React.useState(answer?.how === 'forward' ? answer.files : [])
  const [blank] = React.useState(form)
  const [more, setMore] = React.useState(!!(form.cc || form.bcc))
  const [busy, setBusy] = React.useState(false)
  const file = React.useRef<HTMLInputElement>(null)
  const editable = !row || row.state === 'held'
  const reply = (answer && answer.how !== 'forward') || !!row?.reply_to
  const body = joined(form.body, quote)
  const dirty = !row || JSON.stringify({ ...form, body }) !== JSON.stringify(fromRow(row)) || carry.length > 0
  const touched = row ? dirty : JSON.stringify(form) !== JSON.stringify(blank)
  /** 지우거나 보낸 뒤에는 남긴 글을 저장하지 않는다 */
  const over = React.useRef(false)
  const close = () => {
    over.current = true
    onClose()
  }
  // 열어 둔 초안을 AI 가 고쳤으면, 손대지 않은 동안에만 새 것으로 바꾼다
  const stamp = target.row && `${target.row.state} ${target.row.revision}`
  const [seen, setSeen] = React.useState(stamp)
  if (stamp !== seen) {
    setSeen(stamp)
    if (target.row && !dirty && !busy && target.row.revision !== row?.revision) {
      setRow(target.row)
      setForm(fromRow(target.row))
    }
  }
  const options = senders.filter((a) => a.write || a.account === form.account)
  const set = (k: keyof Form) => (e: { target: { value: string } }) => setForm((f) => ({ ...f, [k]: e.target.value }))

  /** 보낼 때만 주소를 따진다. 그 앞에는 쓰다 만 주소도 그대로 저장한다 */
  const save = async (sending = false): Promise<MailRow | undefined> => {
    if (row && !dirty) return row
    const first = await act('mail.save', {
      ...(row ? { id: row.id } : {}),
      ...(answer && reply && !row ? { reply_to: answer.mail.id } : {}),
      account: form.account,
      to: splitAddresses(form.to),
      cc: splitAddresses(form.cc),
      bcc: splitAddresses(form.bcc),
      subject: form.subject,
      body,
      unfinished: !sending,
    })
    if (!first) return undefined
    let saved: MailRow = first
    // 화면에 없던 첨부가 생겼으면 보내지 않고 다시 보여 준다.
    const same = JSON.stringify(saved.attachments) === JSON.stringify(row?.attachments ?? [])
    const put = (r: MailRow) => {
      setRow(r)
      const now = fromRow(r)
      setForm(quote && now.body.endsWith(quote) ? { ...now, body: now.body.slice(0, -quote.length).trimEnd() } : now)
      if (quote && !now.body.endsWith(quote)) setQuote('')
    }
    put(saved)
    for (const f of carry) {
      const got = answer && (await act('mail.file', { id: answer.mail.id, index: f.index }))
      const now: MailRow | undefined = got && (await act('mail.attach', { id: saved.id, name: got.name, mime: got.mime, data: got.data }))
      if (!now) return undefined
      saved = now
      put(now)
      setCarry((list) => list.filter((x) => x !== f))
    }
    if (!same) toast(t('mail.changed'), { level: 'warn' })
    return same ? saved : undefined
  }

  const run = async (job: () => Promise<unknown>) => {
    setBusy(true)
    await job()
    setBusy(false)
  }

  const send = (again = false) =>
    run(async () => {
      const r = again ? row : await save(true)
      if (!r || !(await act('outputs.release', { id: r.id, revision: r.revision, ...(again ? { again } : {}) }))) return
      toast(t('mail.send_started'), { level: 'info' })
      close()
    })

  const keep = () =>
    run(async () => {
      if (!(await save())) return
      toast(t('mail.saved'), { level: 'ok' })
      close()
    })

  // 쓰던 것을 두고 닫거나 다른 메일로 가면 초안으로 남긴다
  const leave = () => {
    if (!editable || !touched || !form.account) return onClose()
    if (!busy) void keep()
  }
  const left = React.useRef<() => void>(() => {})
  React.useLayoutEffect(() => {
    left.current = () => {
      if (inline && !over.current && row && editable && touched && !busy) void save()
    }
  })
  React.useEffect(() => () => left.current(), [])

  const attach = (files: FileList | null) =>
    run(async () => {
      let now = await save()
      for (const f of files ?? []) {
        if (!now) return
        now = await act('mail.attach', { id: now.id, name: f.name, mime: f.type, data: await base64(f) })
        if (now) setRow(now)
      }
    })

  const done = (method: 'mail.discard' | 'mail.mark_sent') =>
    run(async () => {
      if (row && !(await act(method, { id: row.id }))) return
      close()
    })

  const title = row?.state === 'sent' ? t('mail.tab_sent') : answer?.how === 'forward' ? t('mail.forward') : reply ? t('mail.reply') : row ? t('mail.draft') : t('mail.new')
  const aiNote = row && row.author !== 'app' && editable ? t('mail.review_ai') : undefined
  const footer = editable ? (
    <div className="flex items-center gap-2">
      <input
        ref={file}
        type="file"
        multiple
        hidden
        onChange={(e) => {
          void attach(e.target.files).then(() => {
            if (file.current) file.current.value = ''
          })
        }}
      />
      <Button disabled={busy || !form.account} onClick={() => file.current?.click()}>
        <Paperclip />
        {t('mail.attach')}
      </Button>
      {row ? (
        <IconButton label={t('mail.discard')} disabled={busy} onClick={() => void done('mail.discard')}>
          <Trash2 />
        </IconButton>
      ) : null}
      <div className="flex-1" />
      <Button disabled={busy || !form.account} onClick={() => void keep()}>
        {t('mail.save_draft')}
      </Button>
      <Button variant="primary" disabled={busy || !form.account || !`${form.to}${form.cc}${form.bcc}`.trim()} onClick={() => void send()}>
        <Send />
        {t('mail.send')}
      </Button>
    </div>
  ) : row?.state === 'failed' ? (
    <div className="flex flex-wrap items-center justify-end gap-2">
      <Button disabled={busy} onClick={() => void done('mail.discard')}>
        {t('mail.discard')}
      </Button>
      <Button disabled={busy} onClick={() => void done('mail.mark_sent')}>
        {t('mail.mark_sent')}
      </Button>
      <Button variant="primary" disabled={busy} onClick={() => void send(true)}>
        {t('mail.send_again')}
      </Button>
    </div>
  ) : undefined

  const files = [
    ...(row?.attachments ?? []).map((f) => ({
      ...f,
      key: f.id,
      drop: () =>
        run(async () => {
          const now = await act('mail.detach', { id: row!.id, file: f.id })
          if (now) setRow(now)
        }),
    })),
    ...carry.map((f) => ({ ...f, key: `carry-${f.index}`, drop: async () => setCarry((list) => list.filter((x) => x !== f)) })),
  ]

  const fields = (
    <ScrollArea className="flex-1">
      <div className={cn('flex flex-col gap-4 p-4', inline && 'mx-auto max-w-page px-6')}>
        {row?.state === 'failed' ? <ErrorLine>{t('mail.uncertain_body')}</ErrorLine> : null}
        {row?.error && row.state !== 'sent' ? <ErrorLine>{row.error.key ? tKey(row.error.key, row.error.vars) : row.error.message}</ErrorLine> : null}
        <Field label={t('mail.from')} htmlFor="mail-from">
          <Select
            id="mail-from"
            value={form.account}
            disabled={!editable || reply}
            onValueChange={(account) => setForm((f) => ({ ...f, account }))}
            options={options.map((a) => ({ value: a.account, label: a.from ? `${a.name} · ${a.from.email}` : a.name }))}
          />
        </Field>
        <Field label={t('mail.to')} htmlFor="mail-to">
          <Input id="mail-to" autoComplete="off" autoFocus={!inline && !form.to} readOnly={!editable} value={form.to} onChange={set('to')} placeholder={ADDRESS_EXAMPLE} />
        </Field>
        {more ? (
          <>
            <Field label={t('mail.cc')} htmlFor="mail-cc">
              <Input id="mail-cc" autoComplete="off" readOnly={!editable} value={form.cc} onChange={set('cc')} />
            </Field>
            <Field label={t('mail.bcc')} htmlFor="mail-bcc">
              <Input id="mail-bcc" autoComplete="off" readOnly={!editable} value={form.bcc} onChange={set('bcc')} />
            </Field>
          </>
        ) : editable ? (
          <div>
            <Button size="sm" variant="ghost" onClick={() => setMore(true)}>
              {t('mail.add_cc')}
            </Button>
          </div>
        ) : null}
        <Field label={t('mail.subject')} htmlFor="mail-subject">
          <Input id="mail-subject" autoComplete="off" readOnly={!editable} value={form.subject} onChange={set('subject')} />
        </Field>
        <Field label={t('mail.body')} htmlFor="mail-body">
          <Textarea id="mail-body" rows={14} autoFocus={!inline && !!form.to} readOnly={!editable} value={form.body} onChange={set('body')} />
        </Field>
        {answer?.how === 'forward' && answer.partial ? <p className="text-sub text-ink2">{t('mail.forward_partial')}</p> : null}
        {files.length ? (
          <ul aria-label={t('mail.attachments')} className="flex flex-wrap gap-2">
            {files.map((f) => (
              <li key={f.key} className="min-w-0">
                <FileChip
                  name={f.name}
                  detail={fileSize(f.size)}
                  kind={fileKind(f.name, f.mime)}
                  onRemove={editable && !busy ? () => void f.drop() : undefined}
                  labels={{ remove: t('mail.detach', { name: f.name }) }}
                />
              </li>
            ))}
          </ul>
        ) : null}
        {quote ? (
          <div className="flex flex-col gap-2" data-testid="mail-quote">
            <div className="flex items-center gap-2 text-meta text-ink2">
              <span className="min-w-0 flex-1">{t('mail.quote_on')}</span>
              <Button size="sm" variant="ghost" onClick={() => setQuote('')}>
                {t('mail.quote_drop')}
              </Button>
            </div>
            <blockquote className="line-clamp-6 border-l-2 border-line pl-3 text-sub break-words whitespace-pre-wrap text-ink2 select-text">{quote}</blockquote>
          </div>
        ) : null}
      </div>
    </ScrollArea>
  )

  if (inline)
    return (
      <div className="flex h-full flex-col bg-panel" data-testid="mail-draft">
        <PaneHead
          className="bg-panel"
          title={title}
          leading={
            onBack ? (
              <IconButton size="sm" label={t('mail.back_to_list')} onClick={onBack}>
                <ArrowLeft />
              </IconButton>
            ) : undefined
          }
          actions={aiNote ? <span className="truncate text-meta text-ink2">{aiNote}</span> : undefined}
        />
        {fields}
        {footer ? <div className="shrink-0 border-t border-line p-3">{footer}</div> : null}
      </div>
    )
  return (
    <Sheet open onOpenChange={(o) => !o && leave()}>
      <SheetContent title={title} description={aiNote} closeLabel={t('common.close')} width="lg" footer={footer}>
        {fields}
      </SheetContent>
    </Sheet>
  )
}
