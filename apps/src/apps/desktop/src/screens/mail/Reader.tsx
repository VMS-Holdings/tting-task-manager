// 메일 읽기: 단추 줄 · 제목 · 주고받은 메일. 지난 메일은 한 줄로 접고, 안 읽은 것과 마지막 것을 편다.
import {
  Avatar,
  Button,
  cn,
  EmptyState,
  ErrorLine,
  FileChip,
  IconButton,
  Menu,
  MenuContent,
  MenuItem,
  MenuSeparator,
  MenuTrigger,
  PaneHead,
  ScrollArea,
  Section,
  toast,
} from '@tting-task-manager/ui'
import {
  Archive,
  ArrowLeft,
  ChevronsDownUp,
  ChevronsUpDown,
  CircleEllipsis,
  Clock,
  ExternalLink,
  FolderInput,
  Forward,
  Inbox,
  ListPlus,
  type LucideIcon,
  Mail as MailIcon,
  MailOpen,
  Mails,
  OctagonAlert,
  Reply,
  ReplyAll,
  Star,
  Tag,
  Trash2,
  X,
} from 'lucide-react'
import * as React from 'react'
import { openUrl, revealPath } from '../../api'
import type { MailInbox, MailMessage, MailOpened, MailRow } from '../../api-types'
import { useT } from '../../i18n'
import { fileKind, fileSize } from '../../parts/files'
import { TaskRow } from '../../parts/task'
import { act, useLatest } from '../../shell/data'
import { go, taskRoute } from '../../shell/nav'
import { addressLine, people } from './address'
import { folderTitle } from './Boxes'
import type { Answer } from './Composer'
import { SnoozeItems } from './Filing'
import { MailBody, TextBody } from './MailBody'
import { mailTime, snoozedUntil } from './model'
import { LabelChip } from './ThreadList'
import { useOpened } from './use-mail'

/** 단추 줄과 글쇠와 메뉴가 같이 쓰는 일 */
export interface Does {
  archive: () => void
  inbox: () => void
  spam: () => void
  trash: () => void
  /** `null` 이면 다시 알림을 끈다 */
  snooze: (at: string | null) => void
  read: () => void
  star: () => void
}
/** 고른 메일의 지금 모습. 단추가 무엇을 하는지 정한다 */
export interface Now {
  place: MailMessage['place']
  unread: boolean
  flagged: boolean
  /** 받은 메일이 있다. 보낸 메일만 있으면 옮길 것이 없다 */
  received: boolean
  /** 다시 알릴 때 */
  snoozed: string | null
}
export type AnswerHow = Answer['how']

interface ActionProps {
  now: Now | null
  does: Does
  /** 라벨을 붙이거나 폴더로 옮긴다. `open` 이 없으면 고른 메일의 계정이 여럿이거나 폴더를 쓸 수 없다 */
  filing: { labels: boolean; open?: () => void }
  snooze: { open: boolean; setOpen: (o: boolean) => void; onCustom: () => void }
  onAnswer?: (how: AnswerHow) => void
  onToTask?: () => void
  onBack?: () => void
}

/** 고른 메일(여럿일 수 있다)에 하는 일의 단추. `now` 가 없으면 눌리지 않는다. 칸이 좁으면 몇 개는 「더보기」에 있다 */
export function MailActions({ now, does, filing, snooze, onAnswer, onToTask, onBack }: ActionProps) {
  const t = useT()
  const button = (label: string, Icon: LucideIcon, onClick?: () => void, more?: { icon?: string; testid?: string; wide?: boolean }) => (
    <IconButton label={label} disabled={!now || !onClick} onClick={onClick} data-testid={more?.testid} className={cn(more?.wide && 'hidden @md:inline-flex')}>
      <Icon className={more?.icon} />
    </IconButton>
  )
  const moves = !now || now.received
  const inInbox = !now || now.place === 'inbox' || !now.received
  /** 좁으면 메뉴로 가는 것 */
  const extra: { label: string; icon: LucideIcon; run?: () => void; testid?: string }[] = [
    ...(now?.place === 'spam' ? [] : [{ label: t('mail.to_spam'), icon: OctagonAlert, run: moves ? does.spam : undefined }]),
    { label: t(filing.labels ? 'mail.label_as' : 'mail.move_to_folder'), icon: filing.labels ? Tag : FolderInput, run: moves ? filing.open : undefined },
    { label: now?.unread ? t('mail.mark_read') : t('mail.mark_unread'), icon: now?.unread ? MailOpen : MailIcon, run: moves ? does.read : undefined },
    { label: t('tasks.to_task'), icon: ListPlus, run: onToTask, testid: 'mail-to-task' },
  ]
  return (
    <PaneHead
      className="@container border-transparent bg-panel px-3"
      leading={
        <div className="flex items-center gap-0.5">
          {onBack ? (
            <IconButton label={t('mail.back_to_list')} onClick={onBack}>
              <ArrowLeft />
            </IconButton>
          ) : null}
          {inInbox ? button(t('mail.archive'), Archive, moves ? does.archive : undefined) : button(t(now?.place === 'spam' ? 'mail.not_spam' : 'mail.to_inbox'), Inbox, does.inbox)}
          {button(t('mail.to_trash'), Trash2, now?.place === 'trash' || !moves ? undefined : does.trash)}
          <Menu open={snooze.open} onOpenChange={snooze.setOpen}>
            <MenuTrigger asChild>
              <IconButton label={t('mail.snooze')} disabled={!now?.received || now.place !== 'inbox'}>
                <Clock className={cn(now?.snoozed && 'text-hue-blue')} />
              </IconButton>
            </MenuTrigger>
            <MenuContent align="start">
              <SnoozeItems until={now?.snoozed ?? null} onSnooze={does.snooze} onCustom={snooze.onCustom} />
            </MenuContent>
          </Menu>
          {button(now?.flagged ? t('mail.unstar') : t('mail.star'), Star, does.star, { icon: cn(now?.flagged && 'fill-current text-hue-yellow') })}
          {extra.map((x) => (
            <React.Fragment key={x.label}>{button(x.label, x.icon, x.run, { testid: x.testid, wide: true })}</React.Fragment>
          ))}
          <Menu>
            <MenuTrigger asChild>
              <IconButton label={t('mail.more')} disabled={!now} className="@md:hidden">
                <CircleEllipsis />
              </IconButton>
            </MenuTrigger>
            <MenuContent align="start">
              {extra.map(({ label, icon: Icon, run }) => (
                <MenuItem key={label} disabled={!run} onSelect={run}>
                  <Icon />
                  {label}
                </MenuItem>
              ))}
            </MenuContent>
          </Menu>
        </div>
      }
      actions={
        <div className="flex items-center gap-0.5">
          {button(t('mail.reply'), Reply, onAnswer && (() => onAnswer('reply')))}
          {button(t('mail.reply_all'), ReplyAll, onAnswer && (() => onAnswer('reply_all')))}
          {button(t('mail.forward'), Forward, onAnswer && (() => onAnswer('forward')))}
        </div>
      }
    />
  )
}

export function Nothing({ picked }: { picked: number }) {
  const t = useT()
  return <EmptyState className="flex-1" icon={picked > 1 ? <Mails /> : <MailIcon />} title={picked > 1 ? t('mail.picked', { n: picked }) : t('mail.nothing_open')} />
}

export interface ConversationProps {
  mails: MailMessage[]
  /** 이 대화의 계정 */
  inbox?: MailInbox
  active: boolean
  autoImages: boolean
  onAutoImages?: () => void
  onArchive: () => void
  onUnlabel: (name: string) => void
  onNotSpam: () => void
  /** 다시 알림을 끈다 */
  onWake: () => void
  onAnswer: (how: AnswerHow, mail: MailMessage) => void
  onToTask: (mail: MailMessage) => void
  onStar: (mail: MailMessage) => void
  onUnread: (mail: MailMessage) => void
  onMailto: (address: string) => void
}

/** 대화 하나. 다른 대화를 열면 새로 그린다(`key`) */
export function Conversation({ mails, inbox, active, onArchive, onUnlabel, onNotSpam, onWake, autoImages, onAutoImages, ...p }: ConversationProps) {
  const t = useT()
  const [open, setOpen] = React.useState<Record<string, boolean>>({})
  const fresh = mails.filter((m) => !(m.id in open))
  if (fresh.length) setOpen({ ...open, ...Object.fromEntries(fresh.map((m) => [m.id, m === mails.at(-1) || (!m.seen && !m.sent)])) })
  const all = mails.every((m) => open[m.id])
  const title = mails[0]?.title || t('mail.no_subject')
  const received = mails.filter((m) => !m.sent)
  const spam = received.length > 0 && received.every((m) => m.place === 'spam')
  const until = snoozedUntil(mails)
  const inInbox = !until && received.some((m) => m.place === 'inbox')
  const folders = [...new Set(received.flatMap((m) => (m.place === 'folder' && m.folder ? [m.folder] : [])))]
  const labels = [...new Set(received.flatMap((m) => m.labels))]
  const top = React.useRef<HTMLDivElement>(null)
  // 긴 대화는 처음 펴진 메일부터 보인다
  React.useLayoutEffect(() => {
    const first = top.current?.querySelector('[data-open]')
    const view = top.current?.closest('[data-radix-scroll-area-viewport]')
    if (first && view && first.getBoundingClientRect().top > view.getBoundingClientRect().bottom - view.clientHeight / 3) first.scrollIntoView({ block: 'start' })
  }, [])
  return (
    <ScrollArea className="flex-1">
      <article ref={top} data-testid="mail-reader" className="mx-auto flex max-w-page flex-col px-6 pt-2 pb-10">
        <div className="flex items-start gap-3 pb-2">
          <h2 className="min-w-0 flex-1 text-title font-semibold break-words text-ink select-text">
            {title}
            <span className="ml-2 inline-flex max-w-full flex-wrap items-center gap-1 align-middle">
              {inInbox ? (
                <span className="inline-flex items-center gap-0.5 rounded-sm bg-muted py-0.5 pr-0.5 pl-1.5 text-min font-normal text-ink">
                  {t('mail.inbox')}
                  <ChipX label={t('mail.remove_from_inbox')} onClick={onArchive} />
                </span>
              ) : null}
              {folders.map((f) => (
                <LabelChip key={f} name={f} title={folderTitle(inbox, f)} />
              ))}
              {labels.map((l) => (
                <LabelChip key={l} name={l} title={folderTitle(inbox, l)}>
                  <ChipX label={t('mail.label_off', { name: folderTitle(inbox, l) })} onClick={() => onUnlabel(l)} />
                </LabelChip>
              ))}
            </span>
          </h2>
          {mails.length > 1 ? (
            <IconButton label={all ? t('mail.collapse_all') : t('mail.expand_all')} onClick={() => setOpen(Object.fromEntries(mails.map((m) => [m.id, !all || m === mails.at(-1)])))}>
              {all ? <ChevronsDownUp /> : <ChevronsUpDown />}
            </IconButton>
          ) : null}
        </div>
        {until ? <Banner icon={<Clock className="text-hue-blue" />} text={t('mail.snoozed_until', { at: mailTime(until) })} action={t('mail.snooze_off')} onAction={onWake} /> : null}
        {spam ? <Banner icon={<OctagonAlert className="text-hue-yellow" />} text={t('mail.in_spam')} action={t('mail.not_spam')} onAction={onNotSpam} /> : null}
        <div className="flex flex-col divide-y divide-line">
          {mails.map((m) => (
            <Letter
              key={m.id}
              mail={m}
              open={!!open[m.id]}
              only={mails.length === 1}
              active={active}
              autoImages={autoImages && m.place !== 'spam'}
              onAutoImages={m.place === 'spam' ? undefined : onAutoImages}
              onToggle={() => setOpen({ ...open, [m.id]: !open[m.id] })}
              {...p}
            />
          ))}
        </div>
      </article>
    </ScrollArea>
  )
}

/** 제목 아래에 이 대화가 어디 있는지 알리고, 되돌리는 단추를 둔다 */
function Banner({ icon, text, action, onAction }: { icon: React.ReactNode; text: string; action: string; onAction: () => void }) {
  return (
    <div className="mb-2 flex flex-wrap items-center gap-x-2 gap-y-1 rounded-md bg-tertiary py-1 pr-1 pl-3 text-meta text-ink2 [&>svg]:size-4 [&>svg]:shrink-0">
      {icon}
      <span className="min-w-0 flex-1 basis-48">{text}</span>
      <Button size="sm" variant="ghost" onClick={onAction}>
        {action}
      </Button>
    </div>
  )
}

/** 표를 떼는 단추 */
function ChipX({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" aria-label={label} onClick={onClick} className="tap-target inline-flex size-4 shrink-0 cursor-default items-center justify-center rounded-sm text-ink2 hover:bg-hover hover:text-ink">
      <X className="size-3" />
    </button>
  )
}

function Letter({
  mail: m,
  open,
  only,
  active,
  onToggle,
  onAnswer,
  onToTask,
  onStar,
  onUnread,
  ...p
}: Omit<ConversationProps, 'mails' | 'inbox' | 'onArchive' | 'onUnlabel' | 'onNotSpam' | 'onWake'> & { mail: MailMessage; open: boolean; only: boolean; onToggle: () => void }) {
  const t = useT()
  const [details, setDetails] = React.useState(false)
  const { data: opened, failed } = useOpened(m.id, !open)
  const from = m.from?.name || m.from?.email || ''
  const star = m.sent ? null : (
    <IconButton
      size="sm"
      noTooltip
      label={m.flagged ? t('mail.unstar') : t('mail.star')}
      onClick={(e) => {
        e.stopPropagation()
        onStar(m)
      }}
    >
      <Star className={cn(m.flagged && 'fill-current text-hue-yellow')} />
    </IconButton>
  )
  const when = <time className="shrink-0 text-meta text-ink2">{mailTime(m.at)}</time>
  const avatar = <Avatar name={from} className="mt-0.5 size-8" />

  if (!open)
    return (
      <div className="group relative flex cursor-default gap-3 py-3 hover:bg-hover" data-testid="mail-letter">
        <button type="button" aria-expanded={false} onClick={onToggle} className="absolute inset-0 cursor-default" aria-label={`${from}, ${mailTime(m.at)}`} />
        {avatar}
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <span className="min-w-0 flex-1 truncate text-sub font-semibold text-ink">{from}</span>
            {when}
          </div>
          <div className="flex items-center gap-2">
            <span className="min-w-0 flex-1 truncate text-sub text-ink2">{(m.body ?? '').replace(/\s+/g, ' ')}</span>
            <span className="relative">{star}</span>
          </div>
        </div>
      </div>
    )

  return (
    <section data-open data-testid="mail-letter" aria-label={from} className="flex flex-col gap-3 py-3">
      <div className="flex gap-3">
        {avatar}
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            {only ? (
              <span className="min-w-0 flex-1 truncate text-sub font-semibold text-ink select-text">{from}</span>
            ) : (
              <button type="button" aria-expanded onClick={onToggle} className="min-w-0 flex-1 cursor-default truncate text-left text-sub font-semibold text-ink">
                {from}
              </button>
            )}
            {when}
          </div>
          <div className="flex items-center gap-2">
            <button type="button" aria-expanded={details} title={t('mail.details')} onClick={() => setDetails(!details)} className="min-w-0 flex-1 cursor-default truncate text-left text-sub text-ink2 hover:text-ink">
              {t('mail.to_line', { names: people([...m.to, ...m.cc]) || t('mail.no_recipient') })}
            </button>
            <span className="-my-1 -mr-1.5 flex shrink-0 items-center">
              {star}
              <IconButton size="sm" label={t('mail.reply')} onClick={() => onAnswer('reply', m)}>
                <Reply />
              </IconButton>
              <Menu>
                <MenuTrigger asChild>
                  <IconButton size="sm" label={t('mail.more')}>
                    <CircleEllipsis />
                  </IconButton>
                </MenuTrigger>
                <MenuContent>
                  <MenuItem onSelect={() => onAnswer('reply_all', m)}>
                    <ReplyAll />
                    {t('mail.reply_all')}
                  </MenuItem>
                  <MenuItem onSelect={() => onAnswer('forward', m)}>
                    <Forward />
                    {t('mail.forward')}
                  </MenuItem>
                  {m.sent ? null : (
                    <>
                      <MenuSeparator />
                      <MenuItem onSelect={() => onUnread(m)}>
                        <MailIcon />
                        {t('mail.mark_unread')}
                      </MenuItem>
                      <MenuItem onSelect={() => onToTask(m)}>
                        <ListPlus />
                        {t('tasks.to_task')}
                      </MenuItem>
                    </>
                  )}
                  {m.url ? (
                    <MenuItem onSelect={() => void openUrl(m.url!)}>
                      <ExternalLink />
                      {t('mail.open_original')}
                    </MenuItem>
                  ) : null}
                </MenuContent>
              </Menu>
            </span>
          </div>
        </div>
      </div>
      {details ? <Details rows={[['mail.from', m.from ? [m.from] : []], ['mail.to', m.to], ['mail.cc', m.cc], ['mail.bcc', m.bcc]]} /> : null}
      <MailBody mail={m} opened={opened} failed={failed} {...p} />
      <Files mail={m} opened={opened} />
      {m.sent ? null : <MadeTasks id={m.id} active={active} />}
    </section>
  )
}

function Details({ rows }: { rows: ['mail.from' | 'mail.to' | 'mail.cc' | 'mail.bcc', MailMessage['to']][] }) {
  const t = useT()
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 rounded-md bg-tertiary px-3 py-2 text-meta">
      {rows
        .filter(([, list]) => list.length)
        .map(([label, list]) => (
          <React.Fragment key={label}>
            <dt className="text-ink2">{t(label)}</dt>
            <dd className="min-w-0 break-words text-ink select-text">{addressLine(list)}</dd>
          </React.Fragment>
        ))}
    </dl>
  )
}

/** 첨부. 누르면 다운로드 폴더에 저장한다 */
function Files({ mail: m, opened }: { mail: MailMessage; opened?: MailOpened }) {
  const t = useT()
  const [busy, setBusy] = React.useState<number | null>(null)
  const files = opened?.files.length ? opened.files : null
  if (!files && !m.files.length) return null
  const save = async (index: number) => {
    if (busy !== null) return
    setBusy(index)
    const got = await act('mail.save_file', { id: m.id, index })
    setBusy(null)
    if (got) toast(t('mail.file_saved', { name: got.name }), { level: 'ok', action: { label: t('settings.general.reveal'), onClick: () => void act(revealPath(got.path)) } })
  }
  return (
    <ul aria-label={t('mail.attachments')} className="flex flex-wrap gap-2">
      {files
        ? files.map((f) => (
            <li key={f.index} className="min-w-0">
              <FileChip name={f.name} detail={busy === f.index ? t('common.loading') : fileSize(f.size)} kind={fileKind(f.name, f.mime)} onOpen={() => void save(f.index)} />
            </li>
          ))
        : m.files.map((name, i) => (
            <li key={i} className="min-w-0">
              <FileChip name={name} kind={fileKind(name, '')} faded />
            </li>
          ))}
    </ul>
  )
}

/** 이 메일로 만든 할 일 */
function MadeTasks({ id, active }: { id: string; active: boolean }) {
  const t = useT()
  const made = useLatest('app.made_from', { kind: 'mail', key: id }, { active, scopes: ['tasks'] }).data?.items ?? []
  if (!made.length) return null
  return (
    <div data-testid="made-tasks">
      <Section title={t('tasks.made_here')} count={made.length} bodyClassName="rounded-lg border border-line p-1">
        {made.map((i) => (
          <TaskRow key={i.ref} size="sm" item={i} onClick={() => go(taskRoute(i.ref))} />
        ))}
      </Section>
    </div>
  )
}

/** 이 앱에서 보낸 메일 */
export function SentMail({ row: r, onBack, onMailto }: { row: MailRow; onBack?: () => void; onMailto: (address: string) => void }) {
  const t = useT()
  const from = r.from?.name || r.from?.email || r.connection
  return (
    <>
      <PaneHead
        className="border-transparent bg-panel px-3"
        leading={
          onBack ? (
            <IconButton label={t('mail.back_to_list')} onClick={onBack}>
              <ArrowLeft />
            </IconButton>
          ) : undefined
        }
      />
      <ScrollArea className="flex-1">
        <article data-testid="mail-reader" className="mx-auto flex max-w-page flex-col gap-3 px-6 pt-2 pb-10">
          <h2 className="text-title font-semibold break-words text-ink select-text">{r.subject || t('mail.no_subject')}</h2>
          {r.state === 'sending' ? <p className="text-sub text-ink2">{t('mail.sending')}</p> : null}
          <div className="flex gap-3">
            <Avatar name={from} className="mt-0.5 size-8" />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                <span className="min-w-0 flex-1 truncate text-sub font-semibold text-ink select-text">{from}</span>
                <time className="shrink-0 text-meta text-ink2">{mailTime(r.sent_at ?? r.created_at)}</time>
              </div>
              <Details rows={[['mail.to', r.to], ['mail.cc', r.cc], ['mail.bcc', r.bcc]]} />
            </div>
          </div>
          <TextBody text={r.body} onMailto={onMailto} />
          {r.attachments.length ? (
            <ul aria-label={t('mail.attachments')} className="flex flex-wrap gap-2">
              {r.attachments.map((f) => (
                <li key={f.id} className="min-w-0">
                  <FileChip name={f.name} detail={fileSize(f.size)} kind={fileKind(f.name, f.mime)} />
                </li>
              ))}
            </ul>
          ) : null}
        </article>
      </ScrollArea>
    </>
  )
}

export function LoadFailed({ error, onRetry }: { error: string; onRetry: () => void }) {
  const t = useT()
  return (
    <div className="p-4">
      <ErrorLine onRetry={onRetry} retryLabel={t('common.retry')}>
        {error}
      </ErrorLine>
    </div>
  )
}
