// 메일 목록: 한 줄이 주고받은 메일 묶음 하나다. 고르기 · 별표 · 오른쪽 클릭 메뉴. 글쇠는 MailScreen 이 맡는다.
import { Badge, cn, IconButton, type FileKind } from '@tting-task-manager/ui'
import { Clock, File, FileArchive, FileAudio, FileSpreadsheet, FileText, FileVideo, Image, type LucideIcon, Star } from 'lucide-react'
import * as React from 'react'
import type { MailInbox, MailRow, MailThread } from '../../api-types'
import { useT } from '../../i18n'
import { fileKind } from '../../parts/files'
import { people } from './address'
import { accountHue, folderHue, folderTitle } from './Boxes'
import { type Box, isOf, keyOf, listTime, mailTime, senderNames } from './model'

export type Density = 'dense' | 'compact' | 'default' | 'expanded'
/** 누를 때 함께 누른 글쇠: 하나만 · 더하고 빼기(⌘) · 그 사이 모두(⇧) */
export type PickHow = 'one' | 'toggle' | 'range'

const FILE_ICON: Record<FileKind, [LucideIcon, string]> = {
  image: [Image, 'text-hue-red'],
  video: [FileVideo, 'text-hue-magenta'],
  audio: [FileAudio, 'text-hue-magenta'],
  sheet: [FileSpreadsheet, 'text-hue-green'],
  text: [FileText, 'text-hue-blue'],
  archive: [FileArchive, 'text-hue-yellow'],
  other: [File, 'text-ink2'],
}
/** 한 줄에 이름을 보이는 첨부와 라벨 */
const FILES_SHOWN = 2
const LABELS_SHOWN = 2

const pickHow = (e: React.MouseEvent): PickHow => (e.shiftKey ? 'range' : e.metaKey || e.ctrlKey ? 'toggle' : 'one')
export const rowId = (key: string): string => `mail-row-${key}`

/** 목록 상자. 고른 줄은 `aria-activedescendant` 로 알린다 */
export function ListBox({ label, active, children, ...p }: { label: string; active: string | null; children: React.ReactNode } & React.ComponentProps<'div'>) {
  return (
    <div role="listbox" aria-label={label} aria-multiselectable tabIndex={0} aria-activedescendant={active ? rowId(active) : undefined} className="flex flex-col px-2 pb-6 outline-none select-none" {...p}>
      {children}
    </div>
  )
}

interface RowProps {
  id: string
  on: boolean
  /** 아래 줄과 나누는 선. 고른 줄 곁에는 긋지 않는다 */
  line: boolean
  density: Density
  unread?: boolean
  onClick: (e: React.MouseEvent) => void
  onContextMenu?: (e: React.MouseEvent) => void
}

function RowFrame({ id, on, line, density, unread, children, ...p }: RowProps & { children: React.ReactNode }) {
  const t = useT()
  return (
    <>
      <div
        role="option"
        id={rowId(id)}
        aria-selected={on}
        data-testid="mail-row"
        className={cn('group relative cursor-default rounded-lg pr-3 pl-6 text-sub text-ink [contain-intrinsic-size:auto_5rem] [content-visibility:auto]', on ? 'bg-accent-soft' : 'hover:bg-hover', density === 'dense' ? 'py-1.5' : 'py-2')}
        {...p}
      >
        {unread ? <span role="img" aria-label={t('mail.filter_unread')} className={cn('absolute left-2 size-2 rounded-full bg-accent', density === 'dense' ? 'top-3' : 'top-3.5')} /> : null}
        {children}
      </div>
      <div aria-hidden className={cn('mr-3 ml-6 h-px shrink-0', line && 'bg-line')} />
    </>
  )
}

export function ThreadRow({
  thread: m,
  box,
  account,
  hue,
  labels,
  density,
  onStar,
  ...p
}: Omit<RowProps, 'id' | 'unread'> & {
  thread: MailThread
  box: Box
  /** 여러 계정을 함께 볼 때만 보이는 계정 이름 */
  account?: string
  hue: string
  /** 붙은 라벨. 지금 보고 있는 라벨은 뺀다 */
  labels: LabelInfo[]
  onStar: () => void
}) {
  const t = useT()
  const unread = m.unread.length > 0
  const title = m.title || t('mail.no_subject')
  // 보낸 메일은 받는 사람으로 알아본다
  const mine = box === 'sent' || (m.people.length > 0 && m.people.every((p) => p.me))
  const names = mine ? (
    <span className="min-w-0 truncate font-semibold">{people(m.to) || t('mail.no_recipient')}</span>
  ) : (
    <span className="min-w-0 truncate">
      {senderNames(m.people, t('mail.me')).map((s, i) => (
        <React.Fragment key={i}>
          {i ? ', ' : ''}
          <span className={s.unread || m.people.length === 1 ? 'font-semibold' : 'font-medium'}>{s.text}</span>
        </React.Fragment>
      ))}
    </span>
  )
  const count = m.ids.length > 1 ? <span className="shrink-0 text-meta text-ink2 tabular-nums">{m.ids.length}</span> : null
  const mark = account ? (
    <span className="flex shrink-0 items-center gap-1 text-min text-ink2">
      <span aria-hidden className={cn('size-1.5 rounded-full bg-current', hue)} />
      {account}
    </span>
  ) : null
  const star = (
    <IconButton
      size="sm"
      noTooltip
      label={m.flagged ? t('mail.unstar') : t('mail.star')}
      tabIndex={-1}
      className={cn('-my-1 -mr-1.5', !m.flagged && 'opacity-0 group-hover:opacity-100')}
      onClick={(e) => {
        e.stopPropagation()
        onStar()
      }}
    >
      <Star className={cn(m.flagged && 'fill-current text-hue-yellow')} />
    </IconButton>
  )
  const back = m.returned_at && m.returned_at > m.at ? m.returned_at : null
  const time = (
    <time className={cn('flex shrink-0 items-center gap-1 text-meta tabular-nums', unread ? 'font-medium text-accent' : 'text-ink2')}>
      {back || box === 'snoozed' ? <Clock role="img" aria-label={t('mail.snoozed')} className="size-3.5 text-hue-blue" /> : null}
      {box === 'snoozed' && m.snoozed_until ? mailTime(m.snoozed_until) : listTime(back ?? m.at)}
    </time>
  )
  const chips = labels.length ? (
    <span className="flex min-w-0 shrink-0 items-center gap-1">
      {labels.slice(0, LABELS_SHOWN).map((l) => (
        <LabelChip key={l.name} {...l} />
      ))}
      {labels.length > LABELS_SHOWN ? <span className="text-min text-ink2">+{labels.length - LABELS_SHOWN}</span> : null}
    </span>
  ) : null

  return (
    <RowFrame id={keyOf(m)} density={density} unread={unread} {...p}>
      {density === 'dense' ? (
        <div className="flex items-center gap-2">
          <span className="flex w-1/3 shrink-0 items-center gap-1.5">
            {names}
            {count}
          </span>
          {chips}
          <span className="min-w-0 flex-1 truncate text-ink2">
            <span className="text-ink">{title}</span> {m.snippet}
          </span>
          {star}
          {time}
        </div>
      ) : (
        <>
          <div className="flex items-center gap-1.5">
            {names}
            {count}
            <span className="flex-1" />
            {star}
            {time}
          </div>
          <div className="flex items-center gap-2">
            <span className="min-w-0 flex-1 truncate">{title}</span>
            {chips}
            {density === 'compact' ? mark : null}
          </div>
          {density === 'compact' ? null : (
            <div className="flex items-end gap-2">
              <span className={cn('min-w-0 flex-1 text-ink2', density === 'expanded' ? 'line-clamp-3' : 'truncate')}>{m.snippet}</span>
              {mark}
            </div>
          )}
          {density !== 'compact' && m.files.length ? <Files names={m.files} /> : null}
        </>
      )}
    </RowFrame>
  )
}

export interface LabelInfo {
  name: string
  title: string
}

/** 라벨 하나. `children` 은 뒤에 붙는 단추 */
export function LabelChip({ name, title, children }: LabelInfo & { children?: React.ReactNode }) {
  return (
    <span title={name} className="flex max-w-28 min-w-0 items-center gap-1 rounded-sm bg-muted px-1.5 py-0.5 text-min font-normal text-ink">
      <span aria-hidden className={cn('size-1.5 shrink-0 rounded-full bg-current', folderHue(name))} />
      <span className="truncate">{title}</span>
      {children}
    </span>
  )
}

function Files({ names }: { names: string[] }) {
  return (
    <div className="mt-1 flex min-w-0 items-center gap-1.5">
      {names.slice(0, FILES_SHOWN).map((name, i) => {
        const [Icon, hue] = FILE_ICON[fileKind(name, '')]
        return (
          <span key={i} className="flex min-w-0 items-center gap-1 rounded-sm border border-line bg-panel px-1.5 py-0.5 text-meta text-ink">
            <Icon className={cn('size-3.5 shrink-0', hue)} />
            <span className="truncate">{name}</span>
          </span>
        )
      })}
      {names.length > FILES_SHOWN ? <span className="shrink-0 text-meta text-ink2">+{names.length - FILES_SHOWN}</span> : null}
    </div>
  )
}

/** 이 앱에서 쓴 메일 한 줄 (보낼 메일 · 보낸 메일) */
export function WrittenRow({ row: r, density, ...p }: Omit<RowProps, 'id' | 'unread'> & { row: MailRow }) {
  const t = useT()
  return (
    <RowFrame id={r.id} density={density} {...p}>
      <div className="flex items-center gap-1.5">
        <span className="min-w-0 flex-1 truncate font-semibold">{people([...r.to, ...r.cc, ...r.bcc]) || t('mail.no_recipient')}</span>
        <time className="shrink-0 text-meta text-ink2 tabular-nums">{listTime(r.sent_at ?? r.created_at)}</time>
      </div>
      <div className="flex items-center gap-2">
        <span className="min-w-0 flex-1 truncate">{r.subject || t('mail.no_subject')}</span>
        {r.author !== 'app' && r.state !== 'sent' ? <Badge>{t('mail.by_ai')}</Badge> : null}
        {r.state === 'sending' ? <Badge>{t('mail.sending')}</Badge> : null}
        {r.uncertain && r.state === 'failed' ? <Badge tone="danger">{t('mail.uncertain')}</Badge> : null}
        {r.error && r.state === 'held' ? <Badge tone="warn">{t('mail.not_sent')}</Badge> : null}
      </div>
      {density === 'dense' || density === 'compact' ? null : <div className={cn('text-ink2', density === 'expanded' ? 'line-clamp-3' : 'truncate')}>{r.body.replace(/\s+/g, ' ')}</div>}
      {r.attachments.length && density !== 'dense' && density !== 'compact' ? <Files names={r.attachments.map((f) => f.name)} /> : null}
    </RowFrame>
  )
}

export function ThreadRows({
  items,
  box,
  folder,
  picked,
  density,
  inboxes,
  showAccount,
  onPick,
  onMenu,
  onStar,
}: {
  items: MailThread[]
  box: Box
  /** 지금 보고 있는 폴더나 라벨 */
  folder?: string
  picked: string[]
  density: Density
  inboxes: MailInbox[]
  showAccount: boolean
  onPick: (key: string, how: PickHow) => void
  onMenu: (key: string, at: { x: number; y: number }) => void
  onStar: (m: MailThread) => void
}) {
  const on = (m?: MailThread) => !!m && picked.some((k) => isOf(m, k))
  const inbox = (key: string) => inboxes.find((x) => x.key === key)
  return items.map((m, i) => (
    <ThreadRow
      key={keyOf(m)}
      thread={m}
      box={box}
      labels={m.labels.filter((l) => l !== folder).map((name) => ({ name, title: folderTitle(inbox(m.account), name) }))}
      on={on(m)}
      line={i < items.length - 1 && !on(m) && !on(items[i + 1])}
      density={density}
      account={showAccount ? inbox(m.account)?.name : undefined}
      hue={accountHue(inboxes, m.account)}
      onStar={() => onStar(m)}
      onClick={(e) => onPick(keyOf(m), pickHow(e))}
      onContextMenu={(e) => {
        e.preventDefault()
        onMenu(keyOf(m), { x: e.clientX, y: e.clientY })
      }}
    />
  ))
}
