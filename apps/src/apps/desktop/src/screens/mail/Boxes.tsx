// 메일함 목록: 받은편지함(기본 · 소식 · 알림)과 나머지 메일함. 연결이 여럿이면 메일함마다 계정별로 펼친다.
import { cn, ScrollArea } from '@tting-task-manager/ui'
import { Archive, Bell, ChevronRight, FileText, Inbox, type LucideIcon, Newspaper, Send, Star, Trash2 } from 'lucide-react'
import * as React from 'react'
import type { MailInbox, MailUnread } from '../../api-types'
import { type MsgKey, t as tt, useT } from '../../i18n'
import { useStored } from '../../parts/stored'
import { type View, viewKey } from './model'

interface Place {
  view: View
  label: MsgKey
  icon: LucideIcon
  hue: string
}

const INBOXES: Place[] = [
  { view: { box: 'inbox', category: 'people' }, label: 'mail.cat_people', icon: Inbox, hue: 'text-hue-blue' },
  { view: { box: 'inbox', category: 'news' }, label: 'mail.cat_news', icon: Newspaper, hue: 'text-hue-green' },
  { view: { box: 'inbox', category: 'notices' }, label: 'mail.cat_notices', icon: Bell, hue: 'text-hue-yellow' },
]
const BOXES: Place[] = [
  { view: { box: 'starred' }, label: 'mail.starred', icon: Star, hue: 'text-hue-yellow' },
  { view: { box: 'drafts' }, label: 'mail.tab_drafts', icon: FileText, hue: 'text-hue-cyan' },
  { view: { box: 'sent' }, label: 'mail.tab_sent', icon: Send, hue: 'text-hue-green' },
  { view: { box: 'all' }, label: 'mail.all', icon: Archive, hue: 'text-hue-magenta' },
  { view: { box: 'trash' }, label: 'mail.trash', icon: Trash2, hue: 'text-hue-red' },
]
const samePlace = (a: View, b: View) => a.box === b.box && a.category === b.category
const placeOf = (v: View): Place => [...INBOXES, ...BOXES].find((p) => samePlace(p.view, v)) ?? INBOXES[0]!

/** 목록 위에 보이는 이름: `받은편지함: 기본 · Shop` */
export function viewTitle(v: View, inboxes: MailInbox[]): string {
  const name = tt(placeOf(v).label)
  const account = inboxes.find((i) => i.key === v.account)?.name
  return [v.box === 'inbox' ? tt('mail.inbox_of', { name }) : name, account].filter(Boolean).join(' · ')
}

/** 계정을 가리키는 색. 목록 순서대로 정한다 */
const HUES = ['text-hue-blue', 'text-hue-magenta', 'text-hue-green', 'text-hue-cyan', 'text-hue-yellow', 'text-hue-red']
export const accountHue = (inboxes: MailInbox[], key: string): string => HUES[Math.max(0, inboxes.findIndex((i) => i.key === key)) % HUES.length]!

export function Boxes({ view, inboxes, unread, drafts, onView }: { view: View; inboxes: MailInbox[]; unread: MailUnread[]; drafts: (account?: string) => number; onView: (v: View) => void }) {
  const t = useT()
  const [open, setOpen] = useStored<string[]>('mail-open-boxes', [])
  const count = ({ box, category, account }: View): number => {
    if (box === 'drafts') return drafts(account)
    if (box !== 'inbox') return 0
    return unread.filter((u) => u.category === category && (!account || u.account === account)).reduce((n, u) => n + u.threads, 0)
  }
  const rows = (list: Place[]) =>
    list.map((p) => {
      const key = viewKey(p.view)
      const name = t(p.label)
      const isOpen = open.includes(key)
      const row = (v: View, label: string, more?: Partial<React.ComponentProps<typeof Row>>) => (
        <Row key={viewKey(v)} icon={p.icon} hue={p.hue} label={label} count={count(v)} on={viewKey(view) === viewKey(v)} onSelect={() => onView(v)} {...more} />
      )
      return (
        <React.Fragment key={key}>
          {row(
            p.view,
            name,
            inboxes.length > 1
              ? { open: isOpen, toggleLabel: t('mail.show_accounts', { name }), onToggle: () => setOpen(isOpen ? open.filter((x) => x !== key) : [...open, key]) }
              : undefined,
          )}
          {isOpen && inboxes.length > 1 ? inboxes.map((i) => row({ ...p.view, account: i.key }, i.name, { inner: true })) : null}
        </React.Fragment>
      )
    })
  return (
    <ScrollArea className="h-full">
      <nav aria-label={t('mail.boxes')} data-testid="mail-boxes" className="flex flex-col gap-4 px-2 py-3">
        <Group title={t('mail.inbox')}>{rows(INBOXES)}</Group>
        <Group title={t('mail.boxes')}>{rows(BOXES)}</Group>
      </nav>
    </ScrollArea>
  )
}

function Group({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div>
      <h3 className="px-2 pb-1 text-min font-semibold text-ink2">{title}</h3>
      {children}
    </div>
  )
}

function Row({
  icon: Icon,
  hue,
  label,
  count,
  on,
  inner,
  open,
  toggleLabel,
  onToggle,
  onSelect,
}: {
  icon: LucideIcon
  hue: string
  label: string
  count: number
  on: boolean
  /** 계정별로 펼친 줄 */
  inner?: boolean
  open?: boolean
  toggleLabel?: string
  onToggle?: () => void
  onSelect: () => void
}) {
  return (
    <div className={cn('flex h-8 items-center rounded-md', on ? 'bg-selected' : 'hover:bg-hover', inner && 'pl-5')}>
      {onToggle ? (
        <button type="button" aria-label={toggleLabel} aria-expanded={open} onClick={onToggle} className="tap-target flex h-full w-5 shrink-0 cursor-default items-center justify-center rounded-md text-ink2 hover:text-ink">
          <ChevronRight className={cn('size-3.5 transition-transform', open && 'rotate-90')} />
        </button>
      ) : (
        <span className="w-1.5 shrink-0" />
      )}
      <button type="button" aria-current={on ? 'true' : undefined} onClick={onSelect} className="flex h-full min-w-0 flex-1 cursor-default items-center gap-2 rounded-md pr-2 text-left text-sub text-ink">
        <Icon className={cn('size-4 shrink-0', hue)} />
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {count ? <span className="shrink-0 text-meta font-semibold text-ink2 tabular-nums">{count}</span> : null}
      </button>
    </div>
  )
}
