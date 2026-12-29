// 메일함 목록: 프로필 · 받은편지함(기본 · 소식 · 알림) · 나머지 메일함 · 계정마다의 폴더나 라벨. 연결이 여럿이면 메일함마다 계정별로 펼친다.
import { cn, Menu, MenuContent, MenuItem, MenuRadioGroup, MenuRadioItem, MenuSeparator, MenuTrigger, ScrollArea } from '@tting-task-manager/ui'
import { Archive, Bell, ChevronDown, ChevronRight, Clock, FileText, Folder, Inbox, type LucideIcon, Newspaper, OctagonAlert, Send, Settings2, Star, Tag, Trash2 } from 'lucide-react'
import * as React from 'react'
import type { MailInbox, MailProfile, MailUnread } from '../../api-types'
import { type MsgKey, t as tt, useT } from '../../i18n'
import { useStored } from '../../parts/stored'
import { go, MAIL_PROFILES } from '../../shell/nav'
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
  { view: { box: 'snoozed' }, label: 'mail.snoozed', icon: Clock, hue: 'text-hue-blue' },
  { view: { box: 'drafts' }, label: 'mail.tab_drafts', icon: FileText, hue: 'text-hue-cyan' },
  { view: { box: 'sent' }, label: 'mail.tab_sent', icon: Send, hue: 'text-hue-green' },
  { view: { box: 'all' }, label: 'mail.all', icon: Archive, hue: 'text-hue-magenta' },
  { view: { box: 'spam' }, label: 'mail.spam', icon: OctagonAlert, hue: 'text-hue-yellow' },
  { view: { box: 'trash' }, label: 'mail.trash', icon: Trash2, hue: 'text-hue-red' },
]
const samePlace = (a: View, b: View) => a.box === b.box && a.category === b.category
const placeOf = (v: View): Place => [...INBOXES, ...BOXES].find((p) => samePlace(p.view, v)) ?? INBOXES[0]!

/** 서버에서 부르는 폴더 이름을 화면에 적는 이름으로 */
export const folderTitle = (inbox: MailInbox | undefined, name: string): string => inbox?.folders.find((f) => f.name === name)?.title ?? name

/** 목록 위에 보이는 이름: `받은편지함: 기본 · Shop` */
export function viewTitle(v: View, inboxes: MailInbox[]): string {
  const inbox = inboxes.find((i) => i.key === v.account)
  if (v.folder) return [folderTitle(inbox, v.folder), inboxes.length > 1 ? inbox?.name : ''].filter(Boolean).join(' · ')
  const name = tt(placeOf(v).label)
  return [v.box === 'inbox' ? tt('mail.inbox_of', { name }) : name, inbox?.name].filter(Boolean).join(' · ')
}

/** 계정을 가리키는 색. 목록 순서대로 정한다 */
const HUES = ['text-hue-blue', 'text-hue-magenta', 'text-hue-green', 'text-hue-cyan', 'text-hue-yellow', 'text-hue-red']
export const accountHue = (inboxes: MailInbox[], key: string): string => HUES[Math.max(0, inboxes.findIndex((i) => i.key === key)) % HUES.length]!

/** 폴더나 라벨을 가리키는 색. 이름이 같으면 늘 같은 색이다 */
export const folderHue = (name: string): string => HUES[[...name].reduce((n, c) => (n * 31 + c.codePointAt(0)!) % 9973, 7) % HUES.length]!

export function Boxes({
  view,
  inboxes,
  unread,
  drafts,
  onView,
  profiles,
  profile,
  onProfile,
}: {
  view: View
  /** 고른 프로필이 보는 계정 */
  inboxes: MailInbox[]
  unread: MailUnread[]
  drafts: (account?: string) => number
  onView: (v: View) => void
  /** 연결이 하나면 없다 */
  profiles?: MailProfile[]
  profile?: string
  onProfile: (name: string) => void
}) {
  const t = useT()
  const [open, setOpen] = useStored<string[]>('mail-open-boxes', [])
  const [shut, setShut] = useStored<string[]>('mail-shut-folders', [])
  const count = ({ box, category, account }: View): number => {
    if (box === 'drafts') return drafts(account)
    if (box !== 'inbox') return 0
    return unread.filter((u) => u.category === category && (account ? u.account === account : inboxes.some((i) => i.key === u.account))).reduce((n, u) => n + u.threads, 0)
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
        {profiles ? <Profiles profiles={profiles} profile={profile} onProfile={onProfile} /> : null}
        <Group title={t('mail.inbox')}>{rows(INBOXES)}</Group>
        <Group title={t('mail.boxes')}>{rows(BOXES)}</Group>
        {inboxes
          .filter((i) => i.folders.length)
          .map((i) => (
            <Group
              key={i.key}
              title={[t(i.labels ? 'mail.labels' : 'mail.folders'), inboxes.length > 1 ? i.name : ''].filter(Boolean).join(' · ')}
              open={!shut.includes(i.key)}
              onToggle={() => setShut(shut.includes(i.key) ? shut.filter((k) => k !== i.key) : [...shut, i.key])}
            >
              {i.folders.map((f) => {
                const v: View = { box: 'folder', account: i.key, folder: f.name }
                return <Row key={f.name} icon={i.labels ? Tag : Folder} hue={folderHue(f.name)} label={f.title} depth={f.depth} aligned={inboxes.length > 1} count={0} on={viewKey(view) === viewKey(v)} onSelect={() => onView(v)} />
              })}
            </Group>
          ))}
      </nav>
    </ScrollArea>
  )
}

/** 함께 볼 계정 묶음을 고른다. 묶음은 설정 → 연결에서 만든다 */
function Profiles({ profiles, profile, onProfile }: { profiles: MailProfile[]; profile?: string; onProfile: (name: string) => void }) {
  const t = useT()
  const name = profile ?? t('mail.all_accounts')
  return (
    <Menu>
      <MenuTrigger asChild>
        <button type="button" aria-label={t('mail.profile_now', { name })} className="flex h-8 cursor-default items-center gap-2 rounded-md border border-line bg-panel px-2 text-left text-sub font-semibold text-ink hover:bg-hover">
          <span className="min-w-0 flex-1 truncate">{name}</span>
          <ChevronDown className="size-3.5 shrink-0 text-ink2" />
        </button>
      </MenuTrigger>
      <MenuContent align="start">
        <MenuRadioGroup value={profile ?? ''} onValueChange={onProfile}>
          <MenuRadioItem value="">{t('mail.all_accounts')}</MenuRadioItem>
          {profiles.map((p) => (
            <MenuRadioItem key={p.name} value={p.name}>
              {p.name}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        <MenuSeparator />
        <MenuItem onSelect={() => go(MAIL_PROFILES)}>
          <Settings2 />
          {t('mail.profile_edit')}
        </MenuItem>
      </MenuContent>
    </Menu>
  )
}

/** `onToggle` 을 주면 제목을 눌러 접고 편다 */
function Group({ title, open = true, onToggle, children }: { title: string; open?: boolean; onToggle?: () => void; children: React.ReactNode }) {
  return (
    <div>
      <h3 className="px-2 pb-1 text-min font-semibold text-ink2">
        {onToggle ? (
          <button type="button" aria-expanded={open} onClick={onToggle} className="tap-target flex w-full cursor-default items-center gap-1 text-left hover:text-ink">
            <span className="min-w-0 truncate">{title}</span>
            <ChevronRight className={cn('size-3 shrink-0 transition-transform', open && 'rotate-90')} />
          </button>
        ) : (
          title
        )}
      </h3>
      {open ? children : null}
    </div>
  )
}

const DEPTH_REM = 0.875

function Row({
  icon: Icon,
  hue,
  label,
  count,
  on,
  inner,
  depth = 0,
  aligned,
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
  /** 폴더 안의 폴더 */
  depth?: number
  /** 펼치는 단추가 있는 줄과 아이콘을 맞춘다 */
  aligned?: boolean
  open?: boolean
  toggleLabel?: string
  onToggle?: () => void
  onSelect: () => void
}) {
  return (
    <div className={cn('flex h-8 items-center rounded-md', on ? 'bg-selected' : 'hover:bg-hover', inner && 'pl-5')} style={depth ? { paddingLeft: `${depth * DEPTH_REM}rem` } : undefined}>
      {onToggle ? (
        <button type="button" aria-label={toggleLabel} aria-expanded={open} onClick={onToggle} className="tap-target flex h-full w-5 shrink-0 cursor-default items-center justify-center rounded-md text-ink2 hover:text-ink">
          <ChevronRight className={cn('size-3.5 transition-transform', open && 'rotate-90')} />
        </button>
      ) : (
        <span className={cn('shrink-0', aligned ? 'w-5' : 'w-1.5')} />
      )}
      <button type="button" aria-current={on ? 'true' : undefined} onClick={onSelect} className="flex h-full min-w-0 flex-1 cursor-default items-center gap-2 rounded-md pr-2 text-left text-sub text-ink">
        <Icon className={cn('size-4 shrink-0', hue)} />
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {count ? <span className="shrink-0 text-meta font-semibold text-ink2 tabular-nums">{count}</span> : null}
      </button>
    </div>
  )
}
