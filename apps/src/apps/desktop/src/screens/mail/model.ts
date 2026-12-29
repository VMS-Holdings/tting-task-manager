// 메일 화면의 계산: 메일함 고르기 · 서버 답을 기다리는 변경 · 되돌리기 · 다음에 고를 줄 · 다시 알릴 때 · 인용문 나누기 · 답장 받는 사람.
import type { MailAddr, MailBoxId, MailCategory, MailDone, MailInbox, MailMark, MailMessage, MailPlace, MailProfile, MailThread } from '../../api-types'
import { getLang, hhmm } from '../../i18n'
import { addressText } from './address'

export type Box = MailBoxId | 'drafts'
export interface View {
  box: Box
  category?: MailCategory
  account?: string
  /** 폴더나 라벨의 이름 (`box` 가 `folder`) */
  folder?: string
}

export const viewKey = (v: View): string => [v.box, v.category ?? '', v.account ?? '', v.folder ?? ''].join('/')
/** 이 앱에서 쓴 메일을 보이는 곳. 나머지는 주고받은 메일의 대화다 */
export const isWritten = (b: Box): b is 'drafts' => b === 'drafts'
/** 앱에 모아 두지 않고 메일 서버에서 바로 읽는 메일함 */
export const isLive = (b: Box): boolean => b === 'spam' || b === 'folder'
/** 모아 두지 않은 메일의 id. 답장하거나 할 일로 만들려면 먼저 들인다 */
export const isRemote = (id: string): boolean => id.startsWith('@')
/** 그 메일함을 열어야만 보이는 메일 */
const hidden = (p: MailPlace): boolean => p === 'spam' || p === 'trash'

/** 프로필이 보는 계정. 프로필이 없거나 그 계정이 하나도 남지 않았으면 모두 */
export function scopeOf(inboxes: MailInbox[], profile: MailProfile | undefined): MailInbox[] {
  const own = inboxes.filter((i) => profile?.accounts.includes(i.key))
  return own.length ? own : inboxes
}

/** 메일 서버가 답하기 전에 화면에 먼저 보이는 변경 */
export type Patch = MailMark

const labeled = (labels: string[], { name, on }: NonNullable<Patch['label']>): string[] => (on ? [...new Set([...labels, name])] : labels.filter((l) => l !== name))
/** 받은편지함을 떠나면 다시 알리지 않는다 */
const snoozed = (was: string | null, p: Patch): string | null => (p.snooze !== undefined ? p.snooze : p.place && p.place !== 'inbox' ? null : was)

export function patchMail(m: MailMessage, patches: Patch[]): MailMessage {
  return patches.reduce((x, p) => {
    if (!p.ids.includes(m.id)) return x
    const labels = p.label ? labeled(x.labels, p.label) : x.labels
    if (m.sent) return { ...x, labels }
    return { ...x, labels, seen: p.seen ?? x.seen, flagged: p.flagged ?? x.flagged, place: p.place ?? x.place, folder: p.place ? (p.folder ?? null) : x.folder, snoozed_until: snoozed(x.snoozed_until, p) }
  }, m)
}

const stays = (t: MailThread, { box, folder }: View): boolean => {
  if (box === 'inbox') return t.place === 'inbox' && !t.snoozed_until
  if (box === 'snoozed') return t.place === 'inbox' && !!t.snoozed_until
  if (box === 'spam' || box === 'trash') return t.place === box
  if (box === 'folder') return !hidden(t.place) && (t.place === 'folder' ? t.folder === folder : t.labels.includes(folder!))
  return box === 'sent' || !hidden(t.place)
}

function patchThread(t: MailThread, p: Patch): MailThread {
  const hit = t.ids.filter((id) => p.ids.includes(id))
  if (!hit.length) return t
  const all = hit.length === t.ids.length
  // 한 통만 받은편지함에 있어도 그 대화는 받은편지함에 있다
  const moved = p.place && (all || p.place === 'inbox') ? p.place : undefined
  return {
    ...t,
    unread: p.seen === undefined ? t.unread : p.seen ? t.unread.filter((id) => !hit.includes(id)) : [...new Set([...t.unread, ...hit])],
    // 한 통의 별표를 떼도 다른 메일에 별표가 있을 수 있다
    flagged: p.flagged === undefined || !(p.flagged || all) ? t.flagged : p.flagged,
    labels: p.label && (p.label.on || all) ? labeled(t.labels, p.label) : t.labels,
    place: moved ?? t.place,
    folder: moved ? (p.folder ?? null) : t.folder,
    snoozed_until: all ? snoozed(t.snoozed_until, p) : t.snoozed_until,
  }
}

export function patchThreads(list: MailThread[], patches: Patch[], view: View): MailThread[] {
  if (!patches.length) return list
  return list.map((t) => patches.reduce(patchThread, t)).filter((t, i) => t === list[i] || stays(t, view))
}

/** 한 일을 되돌리는 변경들 */
export function undoOf(done: MailDone, did: MailMark): MailMark[] {
  const back: MailMark[] = done.was.map(({ ids, place, folder, snooze }) => ({ ids, place, ...(folder ? { folder } : {}), ...(snooze ? { snooze } : {}) }))
  if (did.label && done.labeled.length) back.push({ ids: done.labeled, label: { name: did.label.name, on: !did.label.on } })
  return back
}

/** 한 대화에 하는 일의 대상. `ids` 는 옮기거나 표시할 메일이다 */
export type Group = Pick<MailThread, 'ids' | 'account' | 'place' | 'folder' | 'labels' | 'last' | 'flagged' | 'snoozed_until'> & {
  unread: boolean
  /** 받은 메일이 있다. 보낸 메일만 있으면 옮길 것이 없다 */
  received: boolean
}

export const groupOfThread = (t: MailThread): Group => ({ ...t, unread: t.unread.length > 0, received: t.place !== 'gone' || t.people.some((p) => !p.me) })

const PLACES = ['inbox', 'folder', 'archive', 'spam', 'trash'] as const

/** 목록에 없는 대화(링크로 연 것)의 대상. 목록의 줄처럼, 모두 버린 대화가 아니면 버린 메일은 뺀다 */
export function groupOf(mails: MailMessage[]): Group | null {
  const received = mails.filter((m) => !m.sent)
  const thrown = received.length > 0 && received.every((m) => hidden(m.place)) ? received.at(-1)!.place : null
  const shown = mails.filter((m) => (thrown ? m.place === thrown : !hidden(m.place)))
  const last = shown.findLast((m) => !m.sent) ?? shown.at(-1)
  if (!last) return null
  const place = PLACES.find((p) => shown.some((m) => !m.sent && m.place === p)) ?? 'gone'
  return {
    ids: shown.map((m) => m.id),
    account: last.account,
    place,
    folder: shown.find((m) => !m.sent && m.place === place)?.folder ?? null,
    labels: [...new Set(shown.filter((m) => !m.sent).flatMap((m) => m.labels))],
    last: last.id,
    flagged: shown.some((m) => m.flagged),
    snoozed_until: snoozedUntil(mails),
    unread: shown.some((m) => !m.seen && !m.sent),
    received: received.length > 0,
  }
}

/** 받은편지함에서 빼 둔 대화면 다시 알릴 때. 받은편지함의 가장 최근 메일을 따른다 */
export function snoozedUntil(mails: MailMessage[], now = new Date()): string | null {
  const at = mails.findLast((m) => !m.sent && m.place === 'inbox')?.snoozed_until
  return at && new Date(at) > now ? at : null
}

/** 대화는 새 메일이 오면 `id` 가 바뀐다. 가장 오래된 메일로 알아본다 */
export const keyOf = (t: MailThread): string => t.ids[0] ?? t.id
export const isOf = (t: MailThread, key: string): boolean => t.ids.includes(key)

/** `gone` 이 목록에서 빠진 뒤 고를 줄: 바로 아래, 없으면 바로 위 */
export function nextAfter(list: MailThread[], gone: string[]): string | null {
  const out = (t: MailThread) => gone.some((k) => isOf(t, k))
  const at = list.findIndex(out)
  if (at < 0) return null
  const next = list.slice(at).find((t) => !out(t)) ?? list.slice(0, at).at(-1)
  return next ? keyOf(next) : null
}

/** ⇧ 로 고를 때 두 줄 사이 모두 */
export function between(list: MailThread[], a: string, b: string): string[] {
  const [i, j] = [a, b].map((k) => list.findIndex((t) => isOf(t, k))) as [number, number]
  if (i < 0 || j < 0) return [b]
  return list.slice(Math.min(i, j), Math.max(i, j) + 1).map(keyOf)
}

const firstName = (p: MailAddr): string => (p.name ? (/^[\x20-\x7e]+$/.test(p.name) ? p.name.split(/[ ,]/)[0]! : p.name) : p.email.split('@')[0]!)

/** 보낸 사람들. 혼자면 이름 그대로, 여럿이면 짧게 */
export function senderNames(people: MailThread['people'], me: string): { text: string; unread: boolean }[] {
  const one = people.length === 1
  return people.map((p) => ({ text: p.me ? me : one ? p.name || p.email : firstName(p), unread: p.unread }))
}

const upperFirst = (s: string): string => s.slice(0, 1).toLocaleUpperCase() + s.slice(1)
const relativeDay = (n: number): string => upperFirst(new Intl.RelativeTimeFormat(getLang(), { numeric: 'auto' }).format(n, 'day'))
const daysAgo = (d: Date, now: Date): number => Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 86_400_000)

/** 목록의 시각: 오늘은 시각, 어제, 그 앞은 날짜 */
export function listTime(iso: string, now = new Date()): string {
  const d = new Date(iso)
  const ago = daysAgo(d, now)
  if (ago <= 0) return hhmm(iso)
  if (ago === 1) return relativeDay(-1)
  const year = d.getFullYear() === now.getFullYear() ? undefined : 'numeric'
  return d.toLocaleDateString(getLang(), year ? { year, month: 'numeric', day: 'numeric' } : { month: 'short', day: 'numeric' })
}

/** 메일 한 통의 시각과 다시 알릴 때: `어제 19:42` · `내일 08:00` · `12월 3일 (수) 10:58` */
export function mailTime(iso: string, now = new Date()): string {
  const d = new Date(iso)
  const ago = daysAgo(d, now)
  const day =
    Math.abs(ago) <= 1
      ? relativeDay(-ago)
      : d.toLocaleDateString(getLang(), { ...(d.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }), month: 'short', day: 'numeric', weekday: 'short' })
  return `${day} ${hhmm(iso)}`
}

/** 다시 알릴 때의 짧은 표기: `토 08:00` */
export const weekdayTime = (d: Date): string => `${d.toLocaleDateString(getLang(), { weekday: 'short' })} ${hhmm(d.toISOString())}`

const EVENING = 18
const MORNING = 8
/** 이보다 늦으면 오늘 저녁이 너무 가깝다 */
const EVENING_LAST = 17
export type SnoozeKey = 'evening' | 'tomorrow' | 'weekend' | 'next_week'

/** 다시 알릴 때로 고를 만한 시각. 같은 날이 겹치면 앞의 것만 둔다 */
export function snoozeTimes(now = new Date()): { key: SnoozeKey; at: Date }[] {
  const on = (days: number, hour: number) => new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour)
  const day = now.getDay()
  return [
    ...(now.getHours() < EVENING_LAST ? [{ key: 'evening' as const, at: on(0, EVENING) }] : []),
    { key: 'tomorrow', at: on(1, MORNING) },
    // 월요일부터 목요일까지. 금요일의 이번 주말은 내일이다
    ...(day >= 1 && day <= 4 ? [{ key: 'weekend' as const, at: on(6 - day, MORNING) }] : []),
    ...(day ? [{ key: 'next_week' as const, at: on(8 - day, MORNING) }] : []),
  ]
}

/** 메일 앱이 답장 앞에 붙이는 줄 */
const WROTE = [
  /^On .{6,300} wrote:$/,
  /^\d{4}\s?년 .{4,300}작성:?$/,
  /^\d{4}[-./]\s?\d{1,2}[-./]\s?\d{1,2}.{0,300}(작성|님이 작성|のメール|写道|wrote)\s?[:：]$/,
  /^\d{4}年.{4,300}[:：]$/,
  /^El .{6,300} escribió:$/,
  /^Le .{6,300} a écrit\s?:$/,
  /^Em .{6,300} escreveu:$/,
  /^-{3,}\s?(Original Message|원본 메일|원본 메시지|元のメッセージ|原始邮件|Mensaje original|Message d'origine|Mensagem original)\s?-{3,}$/i,
]
const FROM_LINE = /^\*?(From|보낸 ?사람|보낸이|差出人|发件人|De)\s*[:：]\*?\s*\S/
const NEXT_LINE = /^\*?(Sent|Date|To|보낸 ?날짜|날짜|받는 ?사람|받는이|送信日時|宛先|发送时间|收件人|Enviado|Para|Envoyé|À)\s*[:：]/

/** 새로 쓴 글과 그 아래 인용한 지난 메일. 인용문 사이에 답을 적은 메일은 나누지 않는다 */
export function splitQuote(text: string): [body: string, quote: string] {
  const lines = text.split('\n')
  const at = lines.findIndex((raw, i) => {
    const l = raw.trim()
    if (WROTE.some((r) => r.test(l) || (l && r.test(`${l} ${lines[i + 1]?.trim() ?? ''}`)))) return true
    if (FROM_LINE.test(l) && lines.slice(i + 1, i + 5).some((x) => NEXT_LINE.test(x.trim()))) return true
    return l.startsWith('>') && lines.slice(i).every((x) => !x.trim() || x.trim().startsWith('>'))
  })
  if (at <= 0) return [text, '']
  const body = lines.slice(0, at).join('\n').trimEnd()
  const rest = lines.slice(at)
  const quoted = rest.findIndex((x) => x.trim().startsWith('>'))
  const between = quoted >= 0 && rest.slice(quoted).some((x) => x.trim() && !x.trim().startsWith('>'))
  // 전달한 메일은 그 내용이 본문이다
  if (!body.trim() || between || /(^|\n)-{3,} ?Forwarded message ?-{3,}\s*$/i.test(body)) return [text, '']
  return [body, rest.join('\n')]
}

const URLS = /(https?:\/\/[^\s<>"']+[^\s<>"'.,;:!?)\]}])/g
/** 글 속의 주소를 나눈다. 홀수째가 주소다 */
export const splitLinks = (text: string): string[] => text.split(URLS)

/** 답장 받을 사람. 전체 답장이면 나를 뺀 나머지가 참조에 들어간다 */
export function answerTo(m: MailMessage, all: boolean, mine: (string | null | undefined)[]): { to: MailAddr[]; cc: MailAddr[] } {
  const me = new Set(mine.map((x) => x?.toLowerCase()))
  const others = (list: MailAddr[]) => list.filter((a) => !me.has(a.email.toLowerCase()))
  // 내가 보낸 메일에 잇는 답장은 받았던 사람에게 간다
  const to = m.sent || (m.from && me.has(m.from.email.toLowerCase())) ? others(m.to) : m.from ? [m.from] : []
  if (!all) return { to: to.length ? to : m.to, cc: [] }
  const seen = new Set(to.map((a) => a.email.toLowerCase()))
  const cc = others([...m.to, ...m.cc]).filter((a) => !seen.has(a.email.toLowerCase()) && !!seen.add(a.email.toLowerCase()))
  return { to, cc }
}

const fullTime = (iso: string): string => new Date(iso).toLocaleString(getLang(), { dateStyle: 'medium', timeStyle: 'short' })
/** 인용으로 붙이는 글의 상한 */
const QUOTE_MAX = 50_000

/** 답장 아래에 붙는 지난 메일 */
export function quoteOf(m: MailMessage, text: string, wrote: (who: string, at: string) => string): string {
  const lines = text.slice(0, QUOTE_MAX).trim().split('\n')
  return [wrote(m.from ? addressText(m.from) : '', fullTime(m.at)), ...lines.map((l) => (l.startsWith('>') ? `>${l}` : `> ${l}`))].join('\n')
}

/** 전달하는 메일의 글 */
export function forwardOf(m: MailMessage, text: string, label: { from: string; date: string; subject: string; to: string }): string {
  const head = [
    '---------- Forwarded message ---------',
    m.from ? `${label.from}: ${addressText(m.from)}` : '',
    `${label.date}: ${fullTime(m.at)}`,
    `${label.subject}: ${m.title ?? ''}`,
    m.to.length ? `${label.to}: ${m.to.map(addressText).join(', ')}` : '',
  ]
  return `${head.filter(Boolean).join('\n')}\n\n${text.slice(0, QUOTE_MAX).trim()}`
}

export const prefixed = (prefix: 'Re' | 'Fwd', title: string): string =>
  (prefix === 'Re' ? /^(re|회신|답장)\s*:/i : /^(fwd?|전달)\s*:/i).test(title) ? title : `${prefix}: ${title}`
