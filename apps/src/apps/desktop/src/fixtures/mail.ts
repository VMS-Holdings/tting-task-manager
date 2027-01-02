// 고정 자료: 메일. 보내기는 잠깐 뒤 보낸 것으로 바뀐다.
import type { MailAddr, MailRow } from '../api-types'
import { mailSenders } from './accounts'
import { EMPTY, REPORT_OFF } from './data'
import { recordSent } from './mailbox'
import { heldReports, isMessage, isReport, sendMessage, sendReport, takeMessage } from './messenger'
import { FixtureError, type Handlers } from './types'
import { changed } from './changed'

const SEND_MS = 600
const iso = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString()

const addr = (s: string, unfinished = false): MailAddr => {
  const m = /^(.*)<([^>]+)>$/.exec(s.trim())
  const email = (m?.[2] ?? s).trim().toLowerCase()
  const ok = /^[^\s@]+@[^\s@]+$/.test(email)
  if (!ok && unfinished) return { email: s.trim(), name: null }
  if (!ok) throw new FixtureError('invalid', `not an email address: ${s}`)
  return { email, name: m?.[1]?.trim().replaceAll('"', '') || null }
}

const row = (id: string, extra: Partial<MailRow>): MailRow => ({
  id,
  state: 'held',
  account: 'default_smtp',
  connection: 'Personal',
  from: { email: 'alex@naver.test', name: 'Alex' },
  to: [],
  cc: [],
  bcc: [],
  subject: '',
  body: '',
  reply_to: null,
  attachments: [],
  author: 'app',
  revision: `${id}-1`,
  uncertain: false,
  error: null,
  task_id: null,
  created_at: iso(1),
  sent_at: null,
  ...extra,
})

const STATE = {
  next: 10,
  rows: [
    row('mail-1', {
      author: 'agent',
      to: [{ email: 'mina@partner.test', name: 'Mina Park' }],
      cc: [{ email: 'sam@acme.test', name: 'Sam' }],
      subject: 'Re: Quote for the Q1 rollout',
      body: 'Hi Mina,\n\nThe attached quote covers the 40 seats we discussed. We can start on January 12.\n\nBest,\nAlex',
      reply_to: 'rm-1',
      attachments: [{ id: 'f1', name: 'quote-q1.pdf', mime: 'application/pdf', size: 184_320 }],
    }),
    row('mail-2', {
      state: 'failed',
      uncertain: true,
      to: [{ email: 'jun@acme.test', name: 'Jun' }],
      subject: 'Meeting notes',
      body: 'Notes from this morning are below.',
      error: { key: null, message: 'SMTP read: connection closed' },
      created_at: iso(4),
    }),
    row('mail-3', { state: 'sent', to: [{ email: 'lee@acme.test', name: 'Lee' }], subject: 'Lunch on Friday', body: 'Does 12:30 work?', created_at: iso(30), sent_at: iso(29) }),
  ],
}

if (EMPTY) STATE.rows.length = 0

/** 사람이 봐야 하는 메일 (사이드바 배지 · 오늘 화면 「내 차례」가 같은 것을 센다) */
export const waitingMails = (): MailRow[] => STATE.rows.filter((r) => r.state === 'held' || r.state === 'failed')

const find = (id: string) => {
  const r = STATE.rows.find((x) => x.id === id)
  if (!r) throw new FixtureError('not_found', `mail ${id}`)
  return r
}
const touch = (r: MailRow) => {
  r.revision = `${r.id}-${STATE.next++}`
  changed('outputs')
  return r
}

export default {
  'mail.accounts': () => ({ items: mailSenders() }),
  'mail.list': () => ({ items: STATE.rows, waiting: waitingMails().length }),
  'mail.save': ({ id, reply_to, account, to, cc = [], bcc = [], subject, body, unfinished }) => {
    const all = (list: string[]) => list.map((a) => addr(a, unfinished))
    const sender = mailSenders().find((a) => a.account === account)
    if (!sender?.write) throw new FixtureError('forbidden', 'sending mail is off')
    const r = id ? find(id) : row(`mail-${STATE.next++}`, { reply_to: reply_to ?? null, created_at: iso(0) })
    Object.assign(r, { account: sender.account, connection: sender.name, from: sender.from, to: all(to), cc: all(cc), bcc: all(bcc), subject, body, error: null })
    if (!id) STATE.rows.unshift(r)
    return touch(r)
  },
  'mail.attach': ({ id, name, mime, data }) => {
    const r = find(id)
    r.attachments = [...r.attachments, { id: `f${STATE.next++}`, name, mime, size: Math.round(data.length * 0.75) }]
    return touch(r)
  },
  'mail.detach': ({ id, file }) => {
    const r = find(id)
    r.attachments = r.attachments.filter((f) => f.id !== file)
    return touch(r)
  },
  'mail.discard': ({ id }) => {
    STATE.rows = STATE.rows.filter((r) => r.id !== id)
    changed('outputs')
    return null
  },
  'mail.mark_sent': ({ id }) => {
    Object.assign(find(id), { state: 'sent', uncertain: false, sent_at: iso(0) })
    changed('outputs')
    return null
  },
  'outputs.list': ({ state }) => ({ items: state === 'held' ? heldReports() : [], enabled: true }),
  'outputs.cancel': ({ id }) => {
    if (!isMessage(id)) throw new FixtureError('not_found', `output ${id}`)
    takeMessage(id)
    return null
  },
  'outputs.request_plugin': async () => {
    await new Promise((r) => setTimeout(r, 300))
    if (REPORT_OFF) throw new FixtureError('unavailable', 'the team is not taking more reports today', 'server.error.feedback_limit')
    return { accepted: true }
  },
  'outputs.release': ({ id, revision, images }) => {
    if (isReport(id)) return sendReport(images)
    if (isMessage(id)) {
      sendMessage(id)
      return { ok: true }
    }
    const r = find(id)
    for (const a of [...r.to, ...r.cc, ...r.bcc]) addr(a.email)
    if (revision !== r.revision) throw new FixtureError('conflict', 'the draft changed after it was shown')
    r.state = 'sending'
    changed('outputs')
    setTimeout(() => {
      Object.assign(r, { state: 'sent', uncertain: false, error: null, sent_at: iso(0) })
      changed('outputs')
      recordSent(r.id, r.reply_to, r.account.replace('smtp', 'imap'), r.from, r.to, r.cc, r.subject, r.body)
    }, SEND_MS)
    return { ok: true }
  },
} satisfies Handlers
