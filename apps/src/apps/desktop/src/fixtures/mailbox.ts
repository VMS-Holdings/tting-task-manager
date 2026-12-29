// 고정 자료: 메일함 (받은 메일 · 대화 · 읽음 · 별표 · 보관 · 휴지통 · 스팸함 · 라벨과 폴더 · 다시 알림). 사람과 회사는 모두 지어낸 것이다.
import type { MailAddr, MailBoxId, MailCategory, MailDone, MailFile, MailFolder, MailInbox, MailMark, MailMessage, MailOpened, MailPlace, MailThread, MailThreadQuery, MailUnread, ReceivedMail } from '../api-types'
import { connections } from './accounts'
import { changed } from './changed'
import { EMPTY } from './data'
import { FixtureError, type Handlers } from './types'

const PERSONAL = 'default_imap'
const SHOP = 'default_imap_2'
const ADDRESS: Record<string, string> = { [PERSONAL]: 'alex@naver.test', [SHOP]: 'shop@naver.test' }
/** 메일 서버가 답하는 데 걸리는 시간 */
const SERVER_MS = 120
const LIMIT = 60

interface Held extends MailMessage {
  thread: string
  returned_at: string | null
  category: MailCategory
  html: string | null
  parts: MailFile[]
}

const iso = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString()
const tomorrowAt = (hour: number, days = 1): Date => {
  const d = new Date()
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + days, hour)
}
const address = (s: string): MailAddr => {
  const m = /^(.*) <(.+)>$/.exec(s)
  return m ? { name: m[1]!, email: m[2]! } : { name: null, email: s }
}

const MAILS: Held[] = []
interface Extra {
  thread?: string
  account?: string
  category?: MailCategory
  to?: string[]
  cc?: string[]
  html?: string
  files?: [name: string, mime: string, kb: number][]
  unread?: boolean
  flagged?: boolean
  place?: MailPlace
  folder?: string
  labels?: string[]
  /** 다시 알릴 때, 또는 다시 알린 때 */
  snoozed?: Date
  returned?: string
  sent?: boolean
  url?: string
  /** 메일 서버에서 원문을 받지 못한다 */
  lost?: boolean
}
const LOST = new Set<string>()
function put(id: string, hours: number, from: string, title: string, body: string, x: Extra = {}): void {
  const account = x.account ?? PERSONAL
  if (x.lost) LOST.add(id)
  MAILS.push({
    id,
    account,
    title,
    body,
    url: x.url ?? null,
    source: 'imap',
    at: iso(hours),
    from: address(from),
    to: (x.to ?? [ADDRESS[account]!]).map(address),
    cc: (x.cc ?? []).map(address),
    bcc: [],
    files: (x.files ?? []).map((f) => f[0]),
    automated: !!x.category && x.category !== 'people',
    sent: !!x.sent,
    seen: !x.unread,
    flagged: !!x.flagged,
    place: x.folder ? 'folder' : (x.place ?? 'inbox'),
    folder: x.folder ?? null,
    labels: x.labels ?? [],
    snoozed_until: x.snoozed?.toISOString() ?? null,
    returned_at: x.returned ?? null,
    thread: x.thread ?? id,
    category: x.category ?? 'people',
    html: x.html ?? null,
    parts: (x.files ?? []).map(([name, mime, kb], index) => ({ index, name, mime, size: kb * 1024 })),
  })
}

const PDF = 'application/pdf'
const XLSX = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
const ME = 'Alex <alex@naver.test>'
const picture = (name: string) => `https://img.example.com/${name}.png`

const letter = (head: string, color: string, inner: string) => `<html><head><style>
  body { margin: 0; background: whitesmoke; font-family: Helvetica, Arial, sans-serif; color: darkslategray }
  .wrap { background: white } h1 { font-size: 26px; font-weight: 300; margin: 0 0 12px } p { line-height: 1.6; margin: 0 0 14px }
  .button { background: ${color}; color: white; display: inline-block; padding: 12px 28px; text-decoration: none }
</style></head><body><table width="100%" cellpadding="0" cellspacing="0"><tr><td align="center">
<table class="wrap" width="600" cellpadding="0" cellspacing="0"><tr><td align="center" bgcolor="${color}" style="color: white; padding: 14px; letter-spacing: 2px; font-size: 12px">${head}</td></tr>
<tr><td align="center" style="padding: 32px 40px">${inner}</td></tr>
<tr><td align="center" style="padding: 18px; color: gray; font-size: 11px">You get this mail because you signed up. <a href="https://news.example.com/off" style="color: gray">Unsubscribe</a></td></tr></table>
</td></tr></table><img src="${picture('open')}" width="1" height="1"></body></html>`

const notice = (title: string, inner: string) => `<div style="font-family: Helvetica, Arial, sans-serif; max-width: 560px; color: black"><h2 style="font-size: 18px; border-bottom: 1px solid lightgray; padding-bottom: 10px">${title}</h2>${inner}<p style="color: gray; font-size: 12px">This is an automatic message. Replies are not read.</p></div>`

// 사람이 보낸 메일
put('rm-1', 3, 'Mina Park <mina@partner.test>', 'Quote for the Q1 rollout', 'Hi Alex,\n\nCould you send the quote for 40 seats by Wednesday?\n\nMina', { unread: true, to: [ME], url: 'https://mail.example.com/m/rm-1' })
put('trip-1', 52, 'Keith Moore <keith@friends.test>', 'Lake trip in January', 'Hey both,\n\nThe cabin by the lake is free from the 16th to the 18th. Shall I book it?\n\nKeith', { thread: 'trip', labels: ['Travel'], cc: ['Bruce Lin <bruce@friends.test>'] })
put('trip-2', 50, ME, 'Re: Lake trip in January', 'Yes, please book it. I can drive.\n\nAlex', { thread: 'trip', sent: true, to: ['Keith Moore <keith@friends.test>'], cc: ['Bruce Lin <bruce@friends.test>'] })
put('trip-3', 28, 'Bruce Lin <bruce@friends.test>', 'Re: Lake trip in January', 'I am in. I will bring the grill.\n\nOn Mon, Dec 28, 2026 at 9:12 AM Alex <alex@naver.test> wrote:\n> Yes, please book it. I can drive.\n>\n> Alex', { thread: 'trip', cc: ['Keith Moore <keith@friends.test>'] })
put('trip-4', 4, 'Keith Moore <keith@friends.test>', 'Re: Lake trip in January', 'Booked. The plan and a photo of the cabin are attached.\n\nWe should leave on Friday by 3 PM, before the traffic starts.\n\nKeith\n\nOn Tue, Dec 29, 2026 at 6:40 AM Bruce Lin <bruce@friends.test> wrote:\n> I am in. I will bring the grill.', {
  thread: 'trip',
  cc: ['Bruce Lin <bruce@friends.test>'],
  unread: true,
  files: [['cabin.jpg', 'image/jpeg', 2140], ['trip-plan.pdf', PDF, 96]],
  html: '<div dir="ltr"><div>Booked. The plan and a photo of the cabin are attached.</div><div><br></div><div>We should leave on <b>Friday by 3 PM</b>, before the traffic starts. <a href="https://maps.example.com/cabin">Here is the way</a>.</div><div><br></div><div>Keith</div></div><br><div class="gmail_quote"><div>On Tue, Dec 29, 2026 at 6:40 AM Bruce Lin &lt;bruce@friends.test&gt; wrote:</div><blockquote style="margin:0 0 0 8px;border-left:1px solid lightgray;padding-left:8px">I am in. I will bring the grill.</blockquote></div>',
})
put('desk-1', 6, 'Jerry Flores <jerry@build.test>', 'Home office desk', 'Alex, I have time next week to put the desk in. The estimate is attached. Tell me which day suits you.\n\nJerry', { files: [['desk-estimate.xlsx', XLSX, 41]], flagged: true, labels: ['Home'] })
put('lunch-1', 31, 'Ben Johnson <ben@friends.test>', 'Lunch this Friday?', 'Hey Alex, it has been a while. I am near your office on Friday. Lunch?\n\nBen', { thread: 'lunch' })
put('lunch-2', 30, ME, 'Re: Lunch this Friday?', 'Friday is good. Where do you want to go?', { thread: 'lunch', sent: true, to: ['Ben Johnson <ben@friends.test>'] })
put('lunch-3', 9, 'Ben Johnson <ben@friends.test>', 'Re: Lunch this Friday?', '12 at the noodle place sounds great.\n\nSee you on Friday!\n\nBen\n\nOn Mon, Dec 28, 2026 at 8:19 PM Alex <alex@naver.test> wrote:\n\n> Friday is good. Where do you want to go?', { thread: 'lunch' })
put('art-1', 12, 'Samantha Schultz <sam.schultz@read.test>', 'An article you may like', 'I thought you might enjoy this one: https://read.example.com/small-teams\n\nSam')
put('rm-2', 26, 'Jo <jo@friends.test>', 'Photos from the weekend', 'The album link is ready. Tell me which ones you want printed.')
put('order-1', 27, 'Dana Lee <dana@studio.test>', 'Sample colors for the spring set', 'Hello,\n\nHere are the three colors we talked about. The second one can ship in two weeks, the others need four.\n\nDana', { account: SHOP, unread: true, files: [['colors.png', 'image/png', 820]] })
put('order-2', 47, 'Hana Mori <hana@store.test>', 'Can we change the order to 30?', 'Hi, we would like 30 instead of 20. Is it too late to change it?\n\nHana', { account: SHOP, flagged: true })
put('hotel-1', 54, 'Sara Stewart <sara@travel.test>', 'Hotels in London', 'For your trip to London, I would stay near the river. Three places I liked are in the list.\n\nSara', { files: [['hotels.pdf', PDF, 210]], labels: ['Travel'] })
put('ref-1', 77, 'Gregory Gardner <greg@work.test>', 'Asking for a reference', 'Hey Alex! I am applying for a job at your old team. Would you write a few lines for me?\n\nGreg', { files: [['job-post.pdf', PDF, 120]], lost: true })
put('visit-1', 101, 'Aaron Wells <aaron@friends.test>', 'Visiting in February', 'I was thinking of coming over on the second weekend. Are you around?', { thread: 'visit' })
put('visit-2', 99, ME, 'Re: Visiting in February', 'I am. The sofa is yours.', { thread: 'visit', sent: true, to: ['Aaron Wells <aaron@friends.test>'] })
put('fair-1', 125, 'Theo Grant <theo@fair.test>', 'Your table at the spring fair', 'Your table is number 14, next to the entrance. Set-up starts at 8.', { account: SHOP })
put('lease-0', 196, 'Olive Tran <olive@homes.test>', 'Lease papers', 'Please sign the last page. The old copy is attached.', { thread: 'lease', place: 'trash' })
put('lease-1', 190, 'Olive Tran <olive@homes.test>', 'Lease papers', 'The signed copy is attached. Keep it with the first one.', { thread: 'lease', files: [['lease-signed.pdf', PDF, 1480]], place: 'archive', labels: ['Home'] })
put('gym-1', 260, 'Ravi Shah <ravi@friends.test>', 'Climbing on Sunday', 'We start at 10. I have a spare pair of shoes.', { place: 'archive' })
// 다시 알림으로 빼 둔 것과, 다시 알려 돌아온 것
put('piano-1', 34, 'Iris Cole <iris@music.test>', 'Piano lesson times', 'Tuesday at 6 or Thursday at 7. Tell me by the end of the week.\n\nIris', { snoozed: tomorrowAt(8), labels: ['Home'] })
put('print-1', 60, 'Leo Marsh <leo@prints.test>', 'Proofs for the spring labels', 'The second proof is ready. I need your yes before we print.\n\nLeo', { account: SHOP, snoozed: tomorrowAt(8, 3) })
put('dentist-1', 150, 'Dr. Ana Ruiz <ana@dental.test>', 'Your next check-up', 'It is time for your next check-up. Any morning in January works for us.', { returned: iso(26.5) })

// 서버의 폴더와 스팸함에만 있는 것
put('sup-1', 210, 'Marta Klein <marta@linen.test>', 'Linen prices for January', 'The price per roll stays the same. The new sand color costs 4% more.\n\nMarta', { account: SHOP, folder: 'Suppliers', files: [['linen-prices.pdf', PDF, 74]] })
put('@sup-2', 900, 'Oskar Lind <oskar@buttons.test>', 'Wooden buttons, 500 pieces', 'They left our workshop this morning and should reach you in six days.\n\nOskar', { account: SHOP, folder: 'Suppliers' })
put('@ret-1', 1300, 'Hana Mori <hana@store.test>', 'Two aprons to send back', 'Two of them have a loose strap. Can I send them back?\n\nHana', { account: SHOP, folder: 'Orders/Returns' })
put('@trip-old', 4200, 'Sara Stewart <sara@travel.test>', 'Train to Lisbon', 'The night train is full until the 9th. The day train still has seats.\n\nSara', { place: 'archive', labels: ['Travel'] })
put('@prize-1', 14, 'Prize Desk <winner@prizedesk.example>', 'You have been chosen!!!', 'Claim your prize in the next 24 hours. Open the link and enter your details.', { place: 'spam', unread: true, html: notice('You have been chosen!!!', '<p>Claim your prize in the next <b>24 hours</b>.</p><p><a href="https://prizedesk.example.com/claim">Claim now</a></p>') })
put('@loan-1', 70, 'Fast Loans <offer@fastloans.example>', 'Approved: 0% for 60 months', 'No papers, no questions. Answer today.', { place: 'spam', unread: true })
put('@club-1', 90, 'Potters Club <hello@potters.example>', 'Your place in the Saturday class', 'You are in. The class starts at 10, clay is included.', { account: SHOP, place: 'spam', unread: true })
put('sale-1', 300, 'Nora Field <nora@market.test>', 'Old shelf', 'Is the shelf still for sale?', { place: 'trash' })

// 구독 소식
put('tea-1', 2, 'Leaf & Pot <hello@leafandpot.example>', 'Discover the full-leaf tea experience', 'Free shipping on orders over 25. Choose from many loose teas and tools for a slow afternoon.', {
  category: 'news',
  unread: true,
  html: letter('FREE SHIPPING ON ORDERS OVER $25', 'teal', `<img src="${picture('tea')}" width="520" alt="A cup of tea"><h1 style="color: teal; margin-top: 24px">Loose Leaf Love</h1><p>Choose from many loose teas and tools for a slow afternoon.</p><a class="button" href="https://shop.example.com/tea">SHOP LOOSE TEA</a>`),
})
put('type-1', 5, 'The Type Letter <editor@typeletter.example>', 'Issue 88: Numbers that line up', 'Why tables need their own figures, and three free fonts that have them.', {
  category: 'news',
  unread: true,
  html: letter('THE TYPE LETTER · ISSUE 88', 'darkslateblue', '<h1>Numbers that line up</h1><p align="left">Tables are read down as much as across. Figures that share one width let the eye compare them without counting digits.</p><p align="left">This week: how to turn them on, and three free fonts that have them.</p><a class="button" href="https://typeletter.example.com/88">Read the issue</a>'),
})
put('run-1', 11, 'Trail Club <news@trailclub.example>', 'Winter routes near you', 'Five short trails that stay dry in January.', { category: 'news', unread: true, html: letter('TRAIL CLUB', 'darkgreen', `<h1>Winter routes near you</h1><img src="${picture('trail')}" width="520" alt="A forest trail"><p>Five short trails that stay dry in January.</p>`) })
put('book-1', 29, 'Corner Books <hi@cornerbooks.example>', 'New arrivals this week', 'Twelve new books, four of them signed.', { category: 'news' })
put('pack-1', 33, 'Box & Tape <sales@boxandtape.example>', 'Ship lighter: 20% off small boxes', 'Small boxes are 20% off until Sunday.', { account: SHOP, category: 'news', unread: true, html: letter('BOX & TAPE', 'chocolate', '<h1>Ship lighter</h1><p>Small boxes are 20% off until Sunday.</p><a class="button" href="https://shop.example.com/box">See the boxes</a>') })
put('code-1', 58, 'Weekly Diff <weekly@diff.example>', 'Diff 214', 'A short history of the merge queue.', { category: 'news' })
put('seed-1', 80, 'Seed & Soil <letters@seedsoil.example>', 'What to sow in January', 'Peas, broad beans and a little patience.', { category: 'news' })
put('music-1', 130, 'Side B <news@sideb.example>', 'Ten records for a long drive', 'Side one is for the city, side two for the sea.', { category: 'news' })

// 자동 알림
put('ci-1', 1, 'Build Bot <build@ci.example>', '[acme/web] Build failed on main', 'The build on main failed after 4 minutes. 2 of 318 tests failed.', {
  category: 'notices',
  unread: true,
  html: notice('Build failed on main', '<p>The build failed after <b>4 minutes</b>.</p><table cellpadding="8" style="border: 1px solid lightgray"><tr><td>Tests</td><td style="color: crimson">2 of 318 failed</td></tr><tr><td>Branch</td><td>main</td></tr></table><p><a href="https://ci.example.com/run/1">Open the run</a></p>'),
})
put('pay-1', 7, 'Pay Desk <receipts@paydesk.example>', 'Receipt for your payment of $42.00', 'You paid $42.00 to Cloud Rooms. The receipt is attached.', { category: 'notices', files: [['receipt-1042.pdf', PDF, 58]], labels: ['Home/Receipts'] })
put('ship-1', 8, 'Parcel Line <track@parcel.example>', 'Out for delivery today', 'Your parcel arrives between 2 PM and 5 PM.', { account: SHOP, category: 'notices', unread: true })
put('login-1', 23, 'Naver <account@naver.example>', 'New sign-in on a Mac', 'Someone signed in to your account on a Mac. If this was you, there is nothing to do.', { category: 'notices' })
put('cal-1', 49, 'Calendar <calendar@calendar.example>', 'Reminder: Dentist tomorrow at 10:00', 'Dentist, tomorrow at 10:00.', { category: 'notices' })
put('store-1', 53, 'Store Desk <orders@storedesk.example>', 'New order 2091', '1 × Linen apron, sand. Ship by December 30.', { account: SHOP, category: 'notices' })
put('store-2', 75, 'Store Desk <orders@storedesk.example>', 'New order 2087', '2 × Linen apron, moss. Ship by December 29.', { account: SHOP, category: 'notices' })
put('backup-1', 98, 'Backup <status@backup.example>', 'Weekly backup finished', '182 GB copied, no errors.', { category: 'notices' })
put('old-1', 400, 'Survey <ask@survey.example>', 'How was your stay?', 'Two questions, one minute.', { category: 'notices', place: 'trash' })
if (EMPTY) MAILS.length = 0

const folder = (name: string): MailFolder => ({ name, title: name.split('/').at(-1)!, depth: name.split('/').length - 1 })
/** 한 계정은 라벨을, 다른 계정은 폴더를 쓴다 */
const FOLDERS: Record<string, MailFolder[]> = EMPTY ? {} : { [PERSONAL]: ['Home', 'Home/Receipts', 'Travel'].map(folder), [SHOP]: ['Orders', 'Orders/Returns', 'Suppliers'].map(folder) }

const byTime = (a: Held, b: Held) => (a.at < b.at ? -1 : 1)
const inboxes = (): MailInbox[] =>
  connections().flatMap((c) =>
    c.accounts.filter((a) => a.source === 'imap').map((a) => ({ key: a.name, name: c.name, email: ADDRESS[a.name] ?? c.identity, provider: c.provider, can_move: true, labels: a.name === PERSONAL, folders: FOLDERS[a.name] ?? [] })),
  )
const nameOf = (account: string) => inboxes().find((i) => i.key === account)?.name ?? null
const find = (id: string): Held => {
  const m = MAILS.find((x) => x.id === id)
  if (!m) throw new FixtureError('not_found', `mail ${id}`)
  return m
}
const conversation = (id: string): Held[] => {
  const { thread, account } = find(id)
  return MAILS.filter((m) => m.thread === thread && m.account === account).sort(byTime)
}
const isHidden = (m: Held) => m.place === 'trash' || m.place === 'spam'
/** 앱에 모아 두지 않아 스팸함과 폴더에서만 보인다 */
const isRemote = (m: Held) => m.id.startsWith('@') && m.place !== 'inbox'
const isUnread = (m: Held) => !m.seen && !m.sent && !isHidden(m)
const conversations = (): Held[][] => {
  const by = new Map<string, Held[]>()
  for (const m of [...MAILS].sort(byTime)) by.set(`${m.account}/${m.thread}`, [...(by.get(`${m.account}/${m.thread}`) ?? []), m])
  return [...by.values()]
}
const categoryOf = (t: Held[]): MailCategory => {
  const got = t.filter((m) => !m.sent)
  return (got.findLast((m) => m.place === 'inbox') ?? got.at(-1))?.category ?? 'people'
}
/** 다시 알릴 때는 받은편지함의 가장 최근 메일을 따른다 */
const waits = (t: Held[]): string | null => {
  const at = t.findLast((m) => !m.sent && m.place === 'inbox')?.snoozed_until
  return at && new Date(at) > new Date() ? at : null
}
const inInbox = (t: Held[]) => t.some((m) => !m.sent && m.place === 'inbox')
const own = (t: Held[]) => t.filter((m) => !isRemote(m))
const IN: Record<MailBoxId, (t: Held[], folder?: string) => boolean> = {
  inbox: (t) => inInbox(t) && !waits(t),
  snoozed: (t) => inInbox(t) && !!waits(t),
  starred: (t) => own(t).some((m) => m.flagged && !isHidden(m)),
  sent: (t) => t.some((m) => m.sent),
  all: (t) => own(t).some((m) => !isHidden(m)),
  spam: (t) => t.some((m) => m.place === 'spam'),
  trash: (t) => t.some((m) => m.place === 'trash'),
  folder: (t, name) => t.some((m) => !isHidden(m) && (m.place === 'folder' ? m.folder === name : m.labels.includes(name!))),
}

function row(t: Held[], box: MailBoxId): MailThread {
  const shown = t.filter((m) => (box === 'trash' || box === 'spam' ? m.place === box : !isHidden(m)))
  const got = shown.filter((m) => !m.sent)
  const top = (box === 'sent' ? shown.findLast((m) => m.sent) : undefined) ?? shown.at(-1)!
  const people: MailThread['people'] = []
  for (const m of shown) {
    const at = people.find((p) => p.email === m.from!.email)
    if (at) at.unread ||= !m.seen && !m.sent
    else people.push({ ...m.from!, me: m.sent, unread: !m.seen && !m.sent })
  }
  const place = (['inbox', 'folder', 'archive', 'spam', 'trash'] as const).find((p) => got.some((m) => m.place === p)) ?? 'gone'
  const returned = got.findLast((m) => m.place === 'inbox')?.returned_at ?? null
  return {
    id: top.id,
    ids: shown.map((m) => m.id),
    account: top.account,
    title: shown[0]!.title,
    snippet: (top.body ?? '').replace(/\s+/g, ' ').slice(0, 240),
    at: top.at,
    people,
    to: top.to,
    files: [...new Set(shown.flatMap((m) => m.files))],
    last: (got.at(-1) ?? top).id,
    unread: shown.filter((m) => !m.seen && !m.sent).map((m) => m.id),
    flagged: shown.some((m) => m.flagged),
    place,
    folder: got.find((m) => m.place === place)?.folder ?? null,
    labels: [...new Set(got.flatMap((m) => m.labels))].sort(),
    category: categoryOf(t),
    snoozed_until: waits(t),
    returned_at: returned && returned > top.at ? returned : null,
  }
}

function threads({ box = 'inbox', account, accounts, folder: name, category, q, unread, starred, keep = [], limit = LIMIT }: MailThreadQuery): { items: MailThread[]; more: boolean; failed: string[] } {
  const text = q?.trim().toLowerCase()
  const hit = (m: Held) => !text || [m.title, m.body, m.from?.name, m.from?.email, ...m.to.map((a) => a.email)].some((x) => x?.toLowerCase().includes(text))
  const time = (t: MailThread) => (box === 'inbox' ? (t.returned_at ?? t.at) : t.at)
  const all = conversations()
    .filter((t) => IN[box](t, name) && (!account || t[0]!.account === account) && (!accounts || accounts.includes(t[0]!.account)) && (!category || categoryOf(t) === category) && t.some(hit))
    .filter((t) => !(unread || starred) || (unread && t.some((m) => !m.seen && !m.sent)) || (starred && t.some((m) => m.flagged)) || t.some((m) => keep.includes(m.id)))
    .map((t) => row(t, box))
    .sort((a, b) => (box === 'snoozed' ? (a.snoozed_until! < b.snoozed_until! ? -1 : 1) : time(a) < time(b) ? 1 : -1))
  return { items: all.slice(0, limit), more: all.length > limit, failed: [] }
}

const unreadCounts = (): MailUnread[] => {
  const n = new Map<string, MailUnread>()
  for (const t of conversations().filter((x) => IN.inbox(x) && x.some(isUnread))) {
    const [account, category] = [t[0]!.account, categoryOf(t)]
    const key = `${account}/${category}`
    n.set(key, { account, category, threads: (n.get(key)?.threads ?? 0) + 1 })
  }
  return [...n.values()]
}

async function mark({ ids, seen, flagged, place, folder: name, label, snooze }: MailMark): Promise<MailDone> {
  await new Promise((r) => setTimeout(r, SERVER_MS))
  const done: MailDone = { was: [], labeled: [] }
  for (const m of MAILS.filter((x) => ids.includes(x.id))) {
    if (label && m.labels.includes(label.name) !== label.on) {
      m.labels = label.on ? [...m.labels, label.name].sort() : m.labels.filter((l) => l !== label.name)
      done.labeled.push(m.id)
    }
    if (m.sent) continue
    const to = place === 'folder' ? (name ?? null) : null
    if (place && m.place !== 'gone' && (m.place !== place || m.folder !== to)) {
      const was = { place: m.place, ...(m.folder ? { folder: m.folder } : {}), ...(m.snoozed_until ? { snooze: m.snoozed_until } : {}) }
      const same = done.was.find((w) => w.place === was.place && w.folder === was.folder && w.snooze === was.snooze)
      if (same) same.ids.push(m.id)
      else done.was.push({ ...was, ids: [m.id] })
      Object.assign(m, { place, folder: to, snoozed_until: null, returned_at: null })
    }
    if (snooze !== undefined && m.place === 'inbox') Object.assign(m, { snoozed_until: snooze, returned_at: null })
    Object.assign(m, { seen: seen ?? m.seen, flagged: flagged ?? m.flagged })
  }
  changed('mail')
  return done
}

const HUES = ['teal', 'darkgreen', 'steelblue', 'peru']
/** 메일이 부르는 바깥 그림 대신 색을 칠한 그림 */
const drawn = (url: string) => {
  const color = HUES[url.length % HUES.length]!
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="520" height="220"><rect width="520" height="220" fill="${color}" opacity=".25"/><circle cx="400" cy="70" r="36" fill="${color}" opacity=".5"/><path d="M0 220 160 90l110 90 90-60 160 100z" fill="${color}"/></svg>`)}`
}

const received = (m: Held): ReceivedMail => ({ id: m.id, title: m.title, body: m.body, account: nameOf(m.account), created_at: m.at, url: m.url, meta: { from: m.from, to: m.to, cc: m.cc } })
/** 받은 메일 하나 (「할 일로」 · 원문 열기) */
export const receivedMail = (id: string): ReceivedMail => received(find(id))

/** 앱에서 보낸 답장은 그 대화에 든다 */
export function recordSent(id: string, reply: string | null, account: string, from: MailAddr | null, to: MailAddr[], cc: MailAddr[], title: string, body: string): void {
  if (MAILS.some((m) => m.id === id)) return
  const thread = reply ? MAILS.find((m) => m.id === reply) : undefined
  put(id, 0, from ? `${from.name ?? from.email} <${from.email}>` : ME, title, body, { sent: true, thread: thread?.thread, account: thread?.account ?? account })
  Object.assign(find(id), { to, cc })
  changed('memory')
}

export default {
  'mail.boxes': () => ({ items: inboxes(), unread: unreadCounts() }),
  'mail.threads': (q) => threads(q),
  'mail.thread': ({ id }) => ({ items: conversation(id) }),
  'mail.open': async ({ id }): Promise<MailOpened> => {
    const m = find(id)
    await new Promise((r) => setTimeout(r, SERVER_MS))
    return m.sent || LOST.has(id) ? { full: false, html: null, text: null, files: [] } : { full: true, html: m.html, text: m.body, files: m.parts }
  },
  'mail.file': ({ id, index }) => {
    const f = find(id).parts[index]
    if (!f) throw new FixtureError('not_found', `mail file ${index}`)
    return { name: f.name, mime: f.mime, data: btoa(f.name) }
  },
  'mail.save_file': ({ id, index }) => {
    const f = find(id).parts[index]
    if (!f) throw new FixtureError('not_found', `mail file ${index}`)
    return { path: `/Users/alex/Downloads/${f.name}`, name: f.name }
  },
  'mail.images': ({ urls }) => ({ items: Object.fromEntries(urls.map((u) => [u, drawn(u)])) }),
  'mail.mark': mark,
  'mail.keep': ({ id }) => {
    const m = find(id)
    m.id = id.replace(/^@/, '')
    return { id: m.id }
  },
  'mail.folder_add': ({ account, name }) => {
    const all = (FOLDERS[account] ??= [])
    if (!all.some((f) => f.name === name)) FOLDERS[account] = [...all, folder(name)].sort((a, b) => a.name.localeCompare(b.name))
    changed('mail')
    return { name }
  },
  'mail.refresh': async () => {
    await new Promise((r) => setTimeout(r, SERVER_MS))
    return { failed: [] }
  },
  'mail.received': ({ q }) => ({
    items: MAILS.filter((m) => !m.sent && !isRemote(m) && (!q || `${m.title} ${m.body} ${m.from?.name}`.toLowerCase().includes(q.toLowerCase())))
      .sort((a, b) => byTime(b, a))
      .map(received),
  }),
  'mail.read': ({ id }) => receivedMail(id),
} satisfies Handlers
