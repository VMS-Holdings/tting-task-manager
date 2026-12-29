// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import type { MailMessage, MailThread } from '../../api-types'
import { answerTo, between, forwardOf, groupOf, listTime, nextAfter, patchMail, patchThreads, prefixed, quoteOf, senderNames, splitLinks, splitQuote } from './model'

const thread = (id: string, extra: Partial<MailThread> = {}): MailThread => ({
  id, ids: [id], account: 'work', title: id, snippet: null, at: '2026-12-29T01:00:00Z', people: [], files: [], last: id, unread: [], flagged: false, place: 'inbox', category: 'people', ...extra,
})
const mail = (extra: Partial<MailMessage> = {}): MailMessage => ({
  id: 'm', account: 'work', title: 'Quote', body: null, url: null, source: 'imap', at: '2026-12-29T01:00:00Z', from: { email: 'mina@p.test', name: 'Mina' },
  to: [{ email: 'Me@a.test', name: null }], cc: [], files: [], automated: false, sent: false, seen: true, flagged: false, place: 'inbox', ...extra,
})
const ids = (l: MailThread[]) => l.map((t) => t.id)

describe('changes shown before the server answers', () => {
  const list = [thread('a', { ids: ['a0', 'a'], unread: ['a'] }), thread('b'), thread('c')]
  it('moves a conversation out of the box it left', () => {
    const moved = [{ ids: ['a0', 'a'], place: 'archive' as const }]
    expect(ids(patchThreads(list, moved, 'inbox'))).toEqual(['b', 'c'])
    expect(ids(patchThreads(list, moved, 'all'))).toEqual(['a', 'b', 'c'])
    expect(ids(patchThreads(list, [{ ids: ['b'], place: 'trash' }], 'all'))).toEqual(['a', 'c'])
    expect(ids(patchThreads([thread('t', { place: 'trash' })], [{ ids: ['t'], place: 'inbox' }], 'trash'))).toEqual([])
    expect(patchThreads(list, [], 'inbox')).toBe(list)
  })
  it('bringing one mail back brings its conversation back', () => {
    const away = { ids: ['a0', 'a'], place: 'trash' as const }
    expect(ids(patchThreads(list, [away, { ids: ['a'], place: 'inbox' }], 'inbox'))).toEqual(['a', 'b', 'c'])
    expect(ids(patchThreads(list, [{ ids: ['a'], place: 'trash' }], 'inbox'))).toEqual(['a', 'b', 'c'])
  })
  it('a conversation whose other mail was read before stays in the list', () => {
    expect(ids(patchThreads([thread('g', { place: 'gone' })], [{ ids: ['x'], seen: true }], 'inbox'))).toEqual(['g'])
  })
  it('read and star follow the mails they were set on', () => {
    expect(patchThreads(list, [{ ids: ['a'], seen: true }], 'inbox')[0]!.unread).toEqual([])
    expect(patchThreads(list, [{ ids: ['a0'], seen: false }], 'inbox')[0]!.unread).toEqual(['a', 'a0'])
    const starred = [thread('s', { ids: ['s0', 's'], flagged: true })]
    expect(patchThreads(starred, [{ ids: ['s'], flagged: false }], 'inbox')[0]!.flagged).toBe(true)
    expect(patchThreads(starred, [{ ids: ['s0', 's'], flagged: false }], 'inbox')[0]!.flagged).toBe(false)
    expect(patchMail(mail(), [{ ids: ['m'], flagged: true, place: 'trash' }])).toMatchObject({ flagged: true, place: 'trash', seen: true })
    expect(patchMail(mail({ sent: true }), [{ ids: ['m'], seen: false }]).seen).toBe(true)
  })
})

describe('choosing rows', () => {
  const list = [thread('a', { ids: ['a0', 'a'] }), thread('b'), thread('c'), thread('d')]
  it('goes on to the row below, or above at the end', () => {
    expect(nextAfter(list, ['a0'])).toBe('b')
    expect(nextAfter(list, ['b', 'c'])).toBe('d')
    expect(nextAfter(list, ['d'])).toBe('c')
    expect(nextAfter([list[0]!], ['a'])).toBeNull()
  })
  it('takes every row in between, either way', () => {
    expect(between(list, 'c', 'a')).toEqual(['a0', 'b', 'c'])
    expect(between(list, 'gone', 'b')).toEqual(['b'])
  })
})

describe('names and times', () => {
  it('one sender in full, several by first name', () => {
    const p = (name: string | null, me = false) => ({ name, email: 'x.y@z.test', me, unread: false })
    const text = (l: ReturnType<typeof p>[]) => senderNames(l, 'Me').map((x) => x.text)
    expect(text([p('Mina Park')])).toEqual(['Mina Park'])
    expect(text([p('Mina Park'), p(null), p('박민아'), p('Alex', true)])).toEqual(['Mina', 'x.y', '박민아', 'Me'])
  })
  it('today by the clock, then yesterday, then the date', () => {
    const now = new Date(2026, 11, 29, 9, 0)
    const at = (...d: [number, number, number, number, number]) => listTime(new Date(...d).toISOString(), now)
    expect(at(2026, 11, 29, 8, 5)).toBe('08:05')
    expect(at(2026, 11, 28, 23, 59)).toBe('Yesterday')
    expect(at(2026, 11, 3, 8, 5)).toBe('Dec 3')
    expect(at(2025, 11, 3, 8, 5)).toBe('12/3/2025')
  })
})

describe('quoted mail', () => {
  it.each([
    ['Sure.\n\nOn Mon, Dec 28, 2026 at 9:00 AM Mina <mina@p.test> wrote:\n> Can you?', 'Sure.'],
    ['Sure.\n\nOn Mon, Dec 28, 2026 at 9:00 AM Mina Park\n<mina@p.test> wrote:\n\n> Can you?', 'Sure.'],
    ['네, 됩니다.\n\n2026년 12월 28일 (월) 오전 9:00, 박민아 <mina@p.test>님이 작성:\n> 될까요?', '네, 됩니다.'],
    ['네.\n\n-----Original Message-----\nFrom: Mina\nhello', '네.'],
    ['확인했습니다.\n\n보낸 사람: 박민아 <mina@p.test>\n보낸 날짜: 2026년 12월 28일\n받는 사람: 나\n\n본문', '확인했습니다.'],
    ['ok\n> a\n>\n> b\n', 'ok'],
  ])('is folded under what was written: %#', (text, body) => {
    const [b, q] = splitQuote(text)
    expect(b).toBe(body)
    expect(q).not.toBe('')
  })
  it.each([
    'Hello\nFrom: the team\nBye',
    '> only a quote',
    'On Mon, Dec 28, 2026 at 9:00 AM Mina wrote:\n> Can you?',
    'See below\n\nOn Mon, Dec 28, 2026 at 9:00 AM Mina <mina@p.test> wrote:\n> Can you?\nYes.\n> And this?\nNo.',
  ])('stays when there is nothing else to read or answers are in between: %#', (text) => {
    expect(splitQuote(text)).toEqual([text, ''])
  })
})

describe('a conversation opened by a link', () => {
  const at = (id: string, extra: Partial<MailMessage> = {}) => mail({ id, ...extra })
  it('leaves out what is in the trash, unless all of it is', () => {
    expect(groupOf([at('a', { place: 'trash', flagged: true }), at('b', { place: 'archive', seen: false }), at('c', { sent: true })])).toEqual({ ids: ['b', 'c'], account: 'work', place: 'archive', last: 'b', flagged: false, unread: true })
    expect(groupOf([at('a', { place: 'trash' }), at('b', { place: 'trash' }), at('c', { sent: true })])).toMatchObject({ ids: ['a', 'b'], place: 'trash', last: 'b' })
  })
  it('knows mail another app moved away, and mail only I wrote', () => {
    expect(groupOf([at('a', { place: 'gone' })])).toMatchObject({ ids: ['a'], place: 'gone' })
    expect(groupOf([at('a', { sent: true })])).toMatchObject({ ids: ['a'], last: 'a', place: 'gone' })
    expect(groupOf([])).toBeNull()
  })
})

describe('answering', () => {
  it('reply goes to the sender, reply all adds everyone but me', () => {
    const m = mail({ cc: [{ email: 'sam@a.test', name: 'Sam' }, { email: 'mina@p.test', name: null }], to: [{ email: 'me@a.test', name: null }, { email: 'jun@a.test', name: null }] })
    expect(answerTo(m, false, ['me@a.test'])).toEqual({ to: [m.from], cc: [] })
    expect(answerTo(m, true, ['ME@a.test', null]).cc.map((a) => a.email)).toEqual(['jun@a.test', 'sam@a.test'])
  })
  it('going on from my own mail writes to the same people', () => {
    expect(answerTo(mail({ sent: true, from: { email: 'me@a.test', name: null }, to: [{ email: 'lee@a.test', name: 'Lee' }] }), false, ['me@a.test']).to.map((a) => a.email)).toEqual(['lee@a.test'])
  })
  it('quotes the mail and names what is forwarded', () => {
    expect(quoteOf(mail(), 'a\n> b', (who, at) => `${who} | ${at ? 'at' : ''}`)).toBe('Mina <mina@p.test> | at\n> a\n>> b')
    expect(forwardOf(mail(), 'hi', { from: 'From', date: 'Date', subject: 'Subject', to: 'To' })).toMatch(/^-{10} Forwarded message -{9}\nFrom: Mina <mina@p\.test>\nDate: .+\nSubject: Quote\nTo: Me@a\.test\n\nhi$/)
    expect([prefixed('Re', 'RE: a'), prefixed('Re', 'a'), prefixed('Fwd', 'Fw: a'), prefixed('Fwd', 'Re: a')]).toEqual(['RE: a', 'Re: a', 'Fw: a', 'Fwd: Re: a'])
  })
})

describe('splitLinks', () => {
  it('keeps the closing punctuation out of the address', () => {
    expect(splitLinks('See (https://a.test/x?y=1), then https://b.test.')).toEqual(['See (', 'https://a.test/x?y=1', '), then ', 'https://b.test', '.'])
    expect(splitLinks('no address')).toEqual(['no address'])
  })
})
