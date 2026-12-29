// 메일: 메일함 · 목록 · 읽기 세 칸. 받은 메일을 읽고 정리하고, AI 가 쓴 초안도 여기서 사람이 보고 눌러야 나간다.
import {
  Button,
  cn,
  EmptyState,
  FilterChip,
  IconButton,
  Input,
  Menu,
  MenuContent,
  MenuItem,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
  MenuTrigger,
  PaneHead,
  PointMenu,
  Popover,
  PopoverContent,
  PopoverTrigger,
  ResizeHandle,
  ScrollArea,
  Segmented,
  SkeletonList,
  Split,
  SplitPanel,
  toast,
} from '@tting-task-manager/ui'
import { Archive, Check, ChevronDown, Clock, FolderInput, Forward, Inbox, ListFilter, ListPlus, Mail, MailOpen, OctagonAlert, PenLine, RefreshCw, Reply, ReplyAll, Search, SlidersHorizontal, Star, Tag, Trash2 } from 'lucide-react'
import * as React from 'react'
import { call } from '../../api'
import type { MailAccount, MailMark, MailMessage, MailRow, MailThread, MailThreadQuery } from '../../api-types'
import { t as tt, useT } from '../../i18n'
import { HEAD_LABEL, Screen } from '../../parts/screen'
import { useStored } from '../../parts/stored'
import { ToTaskDialog } from '../../parts/to-task'
import { act, useLatest } from '../../shell/data'
import { useDebounced } from '../../shell/debounce'
import { CONNECTIONS, go, replace, type ScreenProps } from '../../shell/nav'
import { isTyping } from '../../shell/shortcuts'
import { pushUndo, undoLast } from '../../shell/undo'
import { useShownTab } from '../../shell/usage'
import { useSettings } from '../settings/useSettings'
import { actionsFor } from './actions'
import { addressLine, people } from './address'
import { Boxes, viewTitle } from './Boxes'
import { type Compose, Composer } from './Composer'
import { type Filing, FolderPicker, SnoozeDialog, SnoozeItems } from './Filing'
import { between, type Box, type Group, groupOf, groupOfThread, isLive, isOf, isRemote, isWritten, keyOf, nextAfter, patchMail, patchThreads, scopeOf, type View, viewKey } from './model'
import { type AnswerHow, Conversation, LoadFailed, Nothing, SentMail, MailActions } from './Reader'
import { type Density, ListBox, type PickHow, rowId, ThreadRows, WrittenRow } from './ThreadList'
import { openMail, useFresh, useMarks, useWidth } from './use-mail'

const HOME: View = { box: 'inbox', category: 'people' }
/** 목록을 한 번에 받는 수. 끝까지 내리면 이만큼 더 받는다 */
const PAGE = 60
/** 「모두 읽음」이 한 번에 다루는 대화 수 */
const ALL_MAX = 10_000
const SEARCH_MS = 150
/** 이만큼 열어 두면 읽은 것으로 본다. 화살표로 지나가는 메일은 그대로 둔다 */
const READ_MS = 400
/** 화면을 보고 있는 동안 새 메일을 받는 간격 */
const REFRESH_MS = 120_000
/** 세 칸 · 두 칸(메일함은 목록 제목에서 고른다) · 한 칸으로 바뀌는 폭 */
const THREE = 860
const TWO = 600
const DENSITIES: Density[] = ['dense', 'compact', 'default', 'expanded']

/** 할 일 본문: 보낸 사람 · 원문 주소 · 메일 글 앞부분 */
const BODY_MAX = 4000
function taskBody(m: MailMessage): string {
  const head = [m.from ? tt('mail.sender', { name: addressLine([m.from]) }) : '', m.url ?? ''].filter(Boolean).join('\n')
  return [head, (m.body ?? '').slice(0, BODY_MAX)].filter(Boolean).join('\n\n')
}

const tabOf = (b: Box) => (b === 'drafts' || b === 'sent' ? b : 'received')
const fromRoute = (tab?: string): View | null => (tab === 'drafts' || tab === 'sent' ? { box: tab } : tab === 'received' ? HOME : null)

export default function MailScreen({ route, active }: ScreenProps) {
  const t = useT()
  const [view, setView] = React.useState<View>(() => fromRoute(route.tab) ?? HOME)
  useShownTab('mail', tabOf(view.box))
  const [q, setQ] = React.useState('')
  const [everywhere, setEverywhere] = React.useState(true)
  const [only, setOnly] = React.useState<{ unread?: true; starred?: true }>({})
  const [limit, setLimit] = React.useState(PAGE)
  const [picked, setPicked] = React.useState<string[]>(route.key ? [route.key] : [])
  const anchor = React.useRef<string | null>(null)
  const [compose, setCompose] = React.useState<{ n: number; target: Compose } | null>(null)
  /** 마지막으로 연 메일 쓰기. 원문을 늦게 받은 앞의 답장이 새로 연 것을 덮지 않게 한다 */
  const wrote = React.useRef(0)
  const write = (target: Compose) => setCompose({ n: ++wrote.current, target })
  const [toTask, setToTask] = React.useState<MailMessage | null>(null)
  const [menu, setMenu] = React.useState<{ x: number; y: number } | null>(null)
  const [filing, setFiling] = React.useState<Filing | null>(null)
  const [snoozing, setSnoozing] = React.useState<'menu' | 'pick' | null>(null)
  const [density, setDensity] = useStored<Density>('mail-density', 'default')
  const [autoImages, setAutoImages] = useStored('mail-auto-images', false)
  const [profileName, setProfile] = useStored('mail-profile', '')
  const [ref, width] = useWidth()
  const search = React.useRef<HTMLInputElement>(null)
  const list = React.useRef<HTMLDivElement>(null)

  const show = (v: View) => {
    setView(v)
    setPicked([])
    setOnly({})
    setLimit(PAGE)
    setQ('')
    // 알림이 데려온 주소를 비워야 같은 알림을 다시 눌러도 그곳으로 간다
    if (route.tab || route.key) replace({ screen: 'mail' })
  }
  React.useEffect(() => {
    const to = fromRoute(route.tab)
    if (to) {
      setView(to)
      setQ('')
      setOnly({})
    }
    if (to || route.key) setPicked(route.key ? [route.key] : [])
  }, [route.tab, route.key])

  // 자료
  const query = useDebounced(q.trim(), SEARCH_MS)
  /** 찾을 때는 전체 메일에서 찾고, 「이 메일함」을 고르면 보던 곳에서 찾는다 */
  const shown: View = query && everywhere ? { box: 'all' } : view
  const written = isWritten(shown.box)
  const filtered = !written && !!(only.unread || only.starred)
  const open = picked.length === 1 ? picked[0]! : null
  const accounts = useLatest('mail.accounts', {}, { active, scopes: ['accounts'] })
  const boxes = useLatest('mail.boxes', {}, { active, scopes: ['memory', 'mail', 'accounts'] })
  const own = useLatest('mail.list', {}, { active, scopes: ['outputs', 'accounts'] })
  const everyInbox = React.useMemo(() => boxes.data?.items ?? [], [boxes.data])
  const profiles = useSettings().data?.mail.profiles ?? []
  const profile = everyInbox.length > 1 ? profiles.find((p) => p.name === profileName && p.accounts.some((a) => everyInbox.some((i) => i.key === a))) : undefined
  /** 프로필이 보는 계정 */
  const inboxes = scopeOf(everyInbox, profile)
  const args: MailThreadQuery = {
    ...(isWritten(shown.box) ? {} : { box: shown.box }),
    ...(shown.account ? { account: shown.account } : profile ? { accounts: inboxes.map((i) => i.key) } : {}),
    ...(shown.folder ? { folder: shown.folder } : {}),
    ...(shown.category ? { category: shown.category } : {}),
    ...(query ? { q: query } : {}),
    ...(written ? {} : only),
    // 거르는 동안 읽은 메일이 목록에서 바로 사라지지 않게 한다
    ...(filtered && open ? { keep: [open] } : {}),
    limit,
  }
  const got = useLatest('mail.threads', args, { active, skip: written, scopes: ['memory', 'mail', 'accounts'] })
  const page = useFresh(got.data, JSON.stringify([viewKey(shown), profile?.name, query, only]))
  const { patches, mark } = useMarks()
  const threads = React.useMemo(() => (written ? [] : patchThreads(page?.items ?? [], patches, { box: shown.box, folder: shown.folder })), [page, patches, written, shown.box, shown.folder])
  const senders = accounts.data?.items ?? []
  const mine = own.data?.items ?? []
  const connection = inboxes.find((i) => i.key === shown.account)?.name
  const isDraft = (r: MailRow) => r.state === 'held' || r.state === 'failed'
  const from = (r: MailRow, name?: string) => (name ? r.connection === name : !profile || inboxes.some((i) => i.name === r.connection))
  const text = query.toLowerCase()
  /** 이 앱에서 쓴 메일: 보낼 메일, 또는 보낸 메일함 맨 위의 지금 보내는 메일 */
  const rows = mine
    .filter((r) => (written ? isDraft(r) : shown.box === 'sent' && r.state === 'sending') && from(r, connection))
    .filter((r) => !text || [r.subject, r.body, addressLine([...r.to, ...r.cc, ...r.bcc])].some((x) => x.toLowerCase().includes(text)))
  const keys = [...rows.map((r) => r.id), ...threads.map(keyOf)]
  /** 고른 것이 이 앱에서 쓴 메일이면 그 줄. 다 보낸 뒤에도 읽던 것을 닫지 않는다 */
  const row = written || shown.box === 'sent' ? mine.find((r) => r.id === open) : undefined
  const conversation = useLatest(
    'mail.thread',
    // 모아 두지 않은 메일은 연 메일함에서 읽는다
    { id: open ?? '', ...(isLive(shown.box) ? { box: args.box, account: threads.find((m) => open && isOf(m, open))?.account ?? shown.account, folder: shown.folder } : {}) },
    { active, skip: !open || written || !!row, scopes: ['memory', 'mail'] },
  )
  const loaded = useFresh(conversation.data, open ?? '')
  const mails = React.useMemo(() => loaded?.items.map((m) => patchMail(m, patches)), [loaded, patches])
  const failed = useFresh(conversation.error ?? undefined, open ?? '')
  const canSend = senders.some((a) => a.write)
  const unconnected = !!accounts.data && !senders.length && !!boxes.data && !inboxes.length && !!own.data && !mine.length

  /** 스팸함이나 폴더에서 본 메일을 앱에 들인다. 들이면 id 가 바뀐다 */
  const kept = async (m: MailMessage): Promise<MailMessage | undefined> => {
    if (!isRemote(m.id)) return m
    const got = await act('mail.keep', { id: m.id })
    if (!got) return undefined
    setPicked((list) => list.map((k) => (k === m.id ? got.id : k)))
    return { ...m, id: got.id }
  }

  /** 읽음을 다룬 메일. 여는 동안 한 번만 붙이고, 손으로 바꾼 것은 건드리지 않는다 */
  const readFor = React.useRef<string | null>(null)

  // 고른 메일에 하는 일
  const target = threads.filter((m) => picked.some((k) => isOf(m, k)))
  const linked = target.length || !mails || row ? null : groupOf(mails)
  const groups: Group[] = target.length ? target.map(groupOfThread) : linked ? [linked] : []

  const leave = (patch: MailMark) => {
    if (!target.length) return
    const after = patchThreads(threads, [patch], shown)
    if (target.every((m) => after.some((x) => isOf(x, keyOf(m))))) return
    const next = nextAfter(threads, target.map(keyOf))
    setPicked(next ? [next] : [])
    anchor.current = next
  }
  const { now, does, filing: fileable, toFolder, label } = actionsFor({
    groups,
    inboxes: everyInbox,
    mark,
    leave,
    onRead: () => {
      readFor.current = open
    },
  })
  const file = () => fileable && setFiling(fileable)
  const starThread = (m: MailThread) => void mark(m.flagged ? { ids: m.ids, flagged: false } : { ids: [m.last], flagged: true })

  // 연 메일은 잠깐 뒤에 읽음이 된다
  React.useEffect(() => {
    readFor.current = null
  }, [open])
  React.useEffect(() => {
    if (!active || !open || !loaded) return
    const h = setTimeout(() => {
      if (readFor.current === open) return
      readFor.current = open
      void mark({ ids: loaded.items.filter((m) => !m.seen && !m.sent && m.place !== 'trash').map((m) => m.id), seen: true })
    }, READ_MS)
    return () => clearTimeout(h)
  }, [active, open, loaded, mark])
  // 다음 메일의 원문을 미리 받아 둔다
  const nextKey = open && !written ? threads[threads.findIndex((m) => isOf(m, open)) + 1]?.id : undefined
  React.useEffect(() => {
    if (!active || !nextKey) return
    const h = setTimeout(() => void openMail(nextKey).catch(() => {}), READ_MS)
    return () => clearTimeout(h)
  }, [active, nextKey])

  const markAllRead = async () => {
    const all = await act('mail.threads', { ...args, unread: true, limit: ALL_MAX })
    const ids = all?.items.flatMap((m) => m.unread) ?? []
    if (!ids.length || !(await mark({ ids, seen: true }))) return
    pushUndo(t('mail.all_read', { n: all!.items.length }), async () => (await mark({ ids, seen: false })) || undefined)
  }

  const answer = async (how: AnswerHow, mail?: MailMessage) => {
    const of = mail ?? mails?.findLast((x) => !x.sent) ?? mails?.at(-1)
    if (!of) return
    const name = everyInbox.find((i) => i.key === of.account)?.name
    if (!senders.some((a) => a.write && (how === 'forward' || a.name === name))) {
      toast(t('mail.reply_off'), { level: 'warn', action: { label: t('mail.open_connections'), onClick: () => go(CONNECTIONS) } })
      return
    }
    const turn = ++wrote.current
    const full = await openMail(of.id).catch(() => undefined)
    const m = await kept(of)
    if (!m || turn !== wrote.current) return
    // 보낸 메일을 남기지 않는 서버의 것은 모아 둔 글이 전부다
    const partial = !full?.full && (!m.sent || m.files.length > 0)
    write({ answer: { mail: m, how, text: full?.text || m.body || '', files: full?.files ?? [], partial, connection: name } })
  }
  /** 새 메일을 보낼 연결: 보고 있는 계정, 없으면 프로필의 첫 계정 */
  const sender = connection ?? (profile ? inboxes[0]?.name : undefined)
  const mailto = (to: string) => write({ to, from: sender })
  const makeTask = async (mail?: MailMessage) => {
    const of = mail ?? mails?.findLast((m) => !m.sent)
    const m = of && (await kept(of))
    if (m) setToTask(m)
  }

  // 새 메일 받기
  const [refreshing, setRefreshing] = React.useState(false)
  const refreshed = React.useRef(0)
  const refresh = async () => {
    setRefreshing(true)
    refreshed.current = Date.now()
    const r = await act('mail.refresh', {})
    setRefreshing(false)
    if (isLive(shown.box)) got.reload()
    if (r?.failed.length) toast(t('mail.refresh_failed', { names: r.failed.join(', ') }), { level: 'warn' })
  }
  const receives = everyInbox.length > 0
  React.useEffect(() => {
    if (!active || !receives) return
    const quietly = () => {
      if (document.hidden || Date.now() - refreshed.current < REFRESH_MS) return
      refreshed.current = Date.now()
      call('mail.refresh', {}).catch(() => {})
    }
    quietly()
    const h = setInterval(quietly, REFRESH_MS / 4)
    return () => clearInterval(h)
  }, [active, receives])

  // 고르기
  /** 마지막으로 고른 줄. 화살표는 여기서 움직인다 */
  const head = React.useRef<string | null>(null)
  const pick = (key: string, how: PickHow = 'one') => {
    head.current = key
    if (how === 'range' && anchor.current && !written) return setPicked(between(threads, anchor.current, key))
    if (how === 'toggle' && !written) {
      const m = threads.find((x) => isOf(x, key))
      const rest = picked.filter((k) => !(m ? isOf(m, k) : k === key))
      setPicked(rest.length < picked.length ? rest : [...picked, key])
    } else setPicked([key])
    anchor.current = key
  }
  React.useEffect(() => {
    if (picked.length <= 1) head.current = picked[0] ?? null
  }, [picked])
  const step = (by: 1 | -1, extend: boolean) => {
    if (!keys.length) return
    const of = head.current && threads.find((m) => isOf(m, head.current!))
    const at = head.current ? keys.indexOf(of ? keyOf(of) : head.current) : -1
    const to = keys[at < 0 ? (by > 0 ? 0 : keys.length - 1) : Math.min(keys.length - 1, Math.max(0, at + by))]!
    pick(to, extend ? 'range' : 'one')
    document.getElementById(rowId(to))?.scrollIntoView({ block: 'nearest' })
  }
  const onKey = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.isComposing || isTyping(e) || document.querySelector('[role=dialog],[role=alertdialog],[role=menu]')) return
    const key = e.key.toLowerCase()
    const cmd = e.metaKey || e.ctrlKey
    const run = (f: () => unknown) => {
      e.preventDefault()
      f()
    }
    if (cmd) {
      if (key === 'z' && !e.shiftKey) return run(undoLast)
      if (key === 'a' && !written && threads.length) return run(() => setPicked(threads.map(keyOf)))
      if (key === 'backspace' && now) return run(does.trash)
      return
    }
    if (e.altKey) return
    // 단추나 메일함에 있을 때 화살표와 Enter 는 그쪽 것이다
    if (key === 'arrowdown' || key === 'j') return run(() => step(1, e.shiftKey))
    if (key === 'arrowup' || key === 'k') return run(() => step(-1, e.shiftKey))
    if (key === 'escape' && picked.length) return run(() => setPicked([]))
    if (key === '/') return run(() => search.current?.focus())
    if (key === 'c' && canSend) return run(() => write({ from: sender }))
    if (!now || written) return
    if (key === 'e') return run(now.place === 'inbox' ? does.archive : does.inbox)
    if (key === '#' || key === 'delete') return run(does.trash)
    if (key === '!') return run(now.place === 'spam' ? does.inbox : does.spam)
    if (key === 'b') return run(() => now.received && now.place === 'inbox' && setSnoozing('menu'))
    if (key === 'l') return run(file)
    if (key === 's') return run(does.star)
    if (key === 'u') return run(does.read)
    if (!mails) return
    if (key === 'r') return run(() => answer('reply'))
    if (key === 'a') return run(() => answer('reply_all'))
    if (key === 'f') return run(() => answer('forward'))
  }
  const keyed = React.useRef(onKey)
  React.useLayoutEffect(() => {
    keyed.current = onKey
  })
  React.useEffect(() => {
    if (!active) return
    const h = (e: KeyboardEvent) => keyed.current(e)
    window.addEventListener('keydown', h)
    return () => window.removeEventListener('keydown', h)
  }, [active])

  // 목록 끝이 보이면 더 받는다
  const more = !written && !!page?.more
  const end = React.useCallback(
    (el: HTMLElement | null) => {
      if (!el) return
      const io = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && setLimit((n) => n + PAGE), { rootMargin: '300px' })
      io.observe(el)
      return () => io.disconnect()
    },
    // 새로 받은 뒤에도 끝이 보이면 또 받는다
    [page],
  )

  const three = width >= THREE
  const two = width >= TWO
  const reading = picked.length > 0
  const back = two ? undefined : () => setPicked([])
  const tree = (
    <Boxes
      view={view}
      inboxes={inboxes}
      unread={boxes.data?.unread ?? []}
      drafts={(a) => mine.filter((r) => isDraft(r) && from(r, inboxes.find((i) => i.key === a)?.name)).length}
      onView={show}
      profiles={everyInbox.length > 1 ? profiles : undefined}
      profile={profile?.name}
      onProfile={(name) => {
        setProfile(name)
        show(view.folder ? HOME : { ...view, account: undefined })
      }}
    />
  )
  const title = viewTitle(shown, inboxes)
  const unreadHere = shown.box === 'inbox' && shown.category !== 'people' && !query ? (boxes.data?.unread ?? []).filter((u) => u.category === shown.category && (shown.account ? u.account === shown.account : inboxes.some((i) => i.key === u.account))).reduce((n, u) => n + u.threads, 0) : 0
  const toggleOnly = (k: 'unread' | 'starred') => {
    setOnly(only[k] ? { ...only, [k]: undefined } : { ...only, [k]: true })
    setLimit(PAGE)
  }
  const nothing = query ? t('mail.search_empty') : filtered ? t('mail.filtered_empty') : shown.box === 'drafts' ? t('mail.drafts_empty') : shown.box === 'sent' ? t('mail.sent_empty') : shown.box === 'snoozed' ? t('mail.snoozed_empty') : t('mail.received_empty')
  const loading = written ? !own.data && !own.error : !page && !got.error
  const error = written ? (own.data ? null : own.error) : page ? null : got.error

  const listPane = (
    <div className="flex h-full flex-col bg-panel">
      <PaneHead
        className="border-transparent bg-panel pr-2"
        title={three ? title : undefined}
        leading={three ? undefined : <BoxPicker title={title}>{tree}</BoxPicker>}
        actions={
          <div className="flex items-center gap-0.5">
            {written ? null : (
              <Menu>
                <MenuTrigger asChild>
                  <IconButton size="sm" label={t('mail.filter')} pressed={filtered}>
                    <ListFilter />
                  </IconButton>
                </MenuTrigger>
                <MenuContent>
                  <CheckItem on={!!only.unread} onSelect={() => toggleOnly('unread')}>
                    {t('mail.filter_unread')}
                  </CheckItem>
                  <CheckItem on={!!only.starred} onSelect={() => toggleOnly('starred')}>
                    {t('mail.starred')}
                  </CheckItem>
                </MenuContent>
              </Menu>
            )}
            <Menu>
              <MenuTrigger asChild>
                <IconButton size="sm" label={t('mail.view_options')}>
                  <SlidersHorizontal />
                </IconButton>
              </MenuTrigger>
              <MenuContent>
                <MenuLabel>{t('mail.density')}</MenuLabel>
                <MenuRadioGroup value={density} onValueChange={(v) => setDensity(v as Density)}>
                  {DENSITIES.map((d) => (
                    <MenuRadioItem key={d} value={d}>
                      {t(`mail.density_${d}`)}
                    </MenuRadioItem>
                  ))}
                </MenuRadioGroup>
                <MenuSeparator />
                <CheckItem on={autoImages} onSelect={() => setAutoImages(!autoImages)}>
                  {t('mail.images_auto')}
                </CheckItem>
              </MenuContent>
            </Menu>
            <IconButton size="sm" label={t('mail.refresh')} disabled={refreshing || !receives} onClick={() => void refresh()}>
              <RefreshCw className={cn(refreshing && 'animate-spin')} />
            </IconButton>
          </div>
        }
      />
      {query ? (
        <Strip>
          <span className="shrink-0">{t('mail.search_in')}</span>
          <Segmented
            aria-label={t('mail.search_in')}
            value={everywhere ? 'all' : 'here'}
            onChange={(v) => {
              setEverywhere(v === 'all')
              setPicked([])
            }}
            options={[
              { value: 'all', label: t('mail.all') },
              { value: 'here', label: viewTitle(view, inboxes) },
            ]}
          />
        </Strip>
      ) : null}
      {filtered ? (
        <Strip>
          <span className="shrink-0">{t('mail.filtered_by')}</span>
          {only.unread ? (
            <FilterChip active aria-label={t('mail.filter_off', { name: t('mail.filter_unread') })} onClick={() => toggleOnly('unread')}>
              {t('mail.filter_unread')}
            </FilterChip>
          ) : null}
          {only.starred ? (
            <FilterChip active aria-label={t('mail.filter_off', { name: t('mail.starred') })} onClick={() => toggleOnly('starred')}>
              {t('mail.starred')}
            </FilterChip>
          ) : null}
        </Strip>
      ) : null}
      {unreadHere ? (
        <Strip>
          <span className="min-w-0 flex-1 truncate">{t('mail.unread_count', { n: unreadHere })}</span>
          <Button size="sm" variant="ghost" onClick={() => void markAllRead()}>
            {t('mail.mark_all_read')}
          </Button>
        </Strip>
      ) : null}
      {page?.failed.length ? (
        <Strip>
          <span className="min-w-0 flex-1 truncate">{t('mail.refresh_failed', { names: page.failed.join(', ') })}</span>
          <Button size="sm" variant="ghost" onClick={got.reload}>
            {t('common.retry')}
          </Button>
        </Strip>
      ) : null}
      <ScrollArea className="flex-1" viewportRef={list}>
        {error ? <LoadFailed error={error} onRetry={written ? own.reload : got.reload} /> : null}
        {loading ? <SkeletonList rows={7} className="p-4" /> : null}
        {!loading && !error && !keys.length ? (
          <EmptyState compact icon={shown.box === 'inbox' ? <Inbox /> : <Mail />} title={nothing} description={query ? undefined : shown.box === 'drafts' ? t('mail.drafts_empty_hint') : shown.box === 'snoozed' ? t('mail.snooze_hint') : undefined} />
        ) : null}
        {keys.length ? (
          <ListBox label={title} active={open}>
            {rows.map((r, i) => (
              <WrittenRow key={r.id} row={r} density={density} on={r.id === open} line={i < keys.length - 1 && r.id !== open && rows[i + 1]?.id !== open} onClick={() => pick(r.id)} />
            ))}
            <ThreadRows
              items={threads}
              box={shown.box}
              folder={shown.folder}
              picked={picked}
              density={density}
              inboxes={everyInbox}
              showAccount={inboxes.length > 1 && !shown.account}
              onPick={pick}
              onStar={starThread}
              onMenu={(key, at) => {
                if (!target.some((m) => isOf(m, key))) pick(key)
                setMenu(at)
              }}
            />
            {more ? (
              <div ref={end}>
                <SkeletonList rows={2} className="px-4 py-3" />
              </div>
            ) : null}
          </ListBox>
        ) : null}
      </ScrollArea>
    </div>
  )

  const readPane = written || row ? (
    <div className="flex h-full flex-col bg-panel">
      {!row ? (
        <Nothing picked={0} />
      ) : isDraft(row) ? (
        <Composer key={row.id} inline target={{ row }} senders={senders} onBack={back} onClose={() => setPicked([])} />
      ) : (
        <SentMail key={row.id} row={row} onBack={back} onMailto={mailto} />
      )}
    </div>
  ) : (
    <div className="flex h-full flex-col bg-panel">
      <MailActions
        now={now}
        does={does}
        filing={{ labels: fileable ? fileable.inbox.labels : inboxes.some((i) => i.labels), open: fileable ? file : undefined }}
        snooze={{ open: snoozing === 'menu', setOpen: (o) => setSnoozing(o ? 'menu' : null), onCustom: () => setSnoozing('pick') }}
        onBack={back}
        onAnswer={mails ? (how) => void answer(how) : undefined}
        onToTask={mails?.some((m) => !m.sent) ? () => void makeTask() : undefined}
      />
      {!open ? (
        <Nothing picked={picked.length} />
      ) : mails?.length ? (
        <Conversation
          key={open}
          mails={mails}
          inbox={everyInbox.find((i) => i.key === mails[0]!.account)}
          active={active}
          autoImages={autoImages}
          onAutoImages={() => setAutoImages(true)}
          onArchive={does.archive}
          onUnlabel={(name) => label(groups, name, false)}
          onNotSpam={does.inbox}
          onWake={() => does.snooze(null)}
          onAnswer={(how, m) => void answer(how, m)}
          onToTask={(m) => void makeTask(m)}
          onStar={(m) => void mark({ ids: [m.id], flagged: !m.flagged })}
          onUnread={(m) => {
            readFor.current = open
            void mark({ ids: [m.id], seen: false })
          }}
          onMailto={mailto}
        />
      ) : failed ? (
        <LoadFailed error={failed} onRetry={conversation.reload} />
      ) : null}
    </div>
  )

  return (
    <Screen
      title={t('mail.title')}
      actions={
        <>
          {unconnected ? null : (
            <Input
              ref={search}
              icon={<Search />}
              className="w-40 @5xl/head:w-field"
              value={q}
              onChange={(e) => {
                setQ(e.target.value)
                setLimit(PAGE)
              }}
              onKeyDown={(e) => {
                if (e.nativeEvent.isComposing) return
                if (e.key === 'Escape') {
                  setQ('')
                  e.currentTarget.blur()
                } else if (e.key === 'ArrowDown' || e.key === 'Enter') {
                  e.preventDefault()
                  e.currentTarget.blur()
                  if (!picked.some((k) => keys.includes(k)) && keys[0]) pick(keys[0])
                }
              }}
              placeholder={t('mail.search')}
              aria-label={t('mail.search')}
            />
          )}
          <Button disabled={!canSend} aria-label={t('mail.new')} onClick={() => write({ from: sender })}>
            <PenLine />
            <span className={HEAD_LABEL}>{t('mail.new')}</span>
          </Button>
        </>
      }
    >
      {unconnected ? (
        <EmptyState
          className="flex-1"
          icon={<Mail />}
          title={t('mail.unconnected')}
          description={t('mail.no_connection')}
          action={
            <Button variant="primary" onClick={() => go(CONNECTIONS)}>
              {t('mail.open_connections')}
            </Button>
          }
        />
      ) : (
        <div ref={ref} className="flex min-h-0 flex-1 flex-col">
          {written && accounts.data && !canSend ? <NoSender senders={senders} /> : null}
          {width ? (
            <Split storageKey="mail" className="flex-1">
              {three ? (
                <SplitPanel id="boxes" defaultSize={188} minSize={150} maxSize={280} groupResizeBehavior="preserve-pixel-size">
                  {tree}
                </SplitPanel>
              ) : null}
              {three ? <ResizeHandle label={t('chat.resize')} /> : null}
              {two || !reading ? (
                <SplitPanel id="list" defaultSize={340} minSize={240} {...(two ? { maxSize: 560, groupResizeBehavior: 'preserve-pixel-size' as const } : {})}>
                  {listPane}
                </SplitPanel>
              ) : null}
              {two ? <ResizeHandle label={t('chat.resize')} /> : null}
              {two || reading ? (
                <SplitPanel id="reader" minSize={280}>
                  {readPane}
                </SplitPanel>
              ) : null}
            </Split>
          ) : null}
        </div>
      )}
      {menu && now ? (
        <PointMenu at={menu} onClose={() => setMenu(null)}>
          {now.received ? (
            <>
              {now.place === 'inbox' ? (
                <MenuItem shortcut="E" onSelect={does.archive}>
                  <Archive />
                  {t('mail.archive')}
                </MenuItem>
              ) : (
                <MenuItem shortcut="E" onSelect={does.inbox}>
                  <Inbox />
                  {t(now.place === 'spam' ? 'mail.not_spam' : 'mail.to_inbox')}
                </MenuItem>
              )}
              {now.place === 'trash' ? null : (
                <MenuItem shortcut="#" onSelect={does.trash}>
                  <Trash2 />
                  {t('mail.to_trash')}
                </MenuItem>
              )}
              {now.place === 'spam' ? null : (
                <MenuItem shortcut="!" onSelect={does.spam}>
                  <OctagonAlert />
                  {t('mail.to_spam')}
                </MenuItem>
              )}
              {now.place === 'inbox' ? (
                <MenuSub>
                  <MenuSubTrigger>
                    <span className="flex items-center gap-2">
                      <Clock />
                      {t('mail.snooze')}
                    </span>
                  </MenuSubTrigger>
                  <MenuSubContent>
                    <SnoozeItems until={now.snoozed} onSnooze={does.snooze} onCustom={() => setSnoozing('pick')} />
                  </MenuSubContent>
                </MenuSub>
              ) : null}
              {fileable ? (
                <MenuItem shortcut="L" onSelect={file}>
                  {fileable.inbox.labels ? <Tag /> : <FolderInput />}
                  {t(fileable.inbox.labels ? 'mail.label_as' : 'mail.move_to_folder')}
                </MenuItem>
              ) : null}
              <MenuSeparator />
              <MenuItem shortcut="U" onSelect={does.read}>
                {now.unread ? <MailOpen /> : <Mail />}
                {now.unread ? t('mail.mark_read') : t('mail.mark_unread')}
              </MenuItem>
            </>
          ) : null}
          <MenuItem shortcut="S" onSelect={does.star}>
            <Star />
            {now.flagged ? t('mail.unstar') : t('mail.star')}
          </MenuItem>
          {open ? (
            <>
              <MenuSeparator />
              <MenuItem shortcut="R" onSelect={() => void answer('reply')}>
                <Reply />
                {t('mail.reply')}
              </MenuItem>
              <MenuItem shortcut="A" onSelect={() => void answer('reply_all')}>
                <ReplyAll />
                {t('mail.reply_all')}
              </MenuItem>
              <MenuItem shortcut="F" onSelect={() => void answer('forward')}>
                <Forward />
                {t('mail.forward')}
              </MenuItem>
              {now.received ? (
                <>
                  <MenuSeparator />
                  <MenuItem onSelect={() => void makeTask()}>
                    <ListPlus />
                    {t('tasks.to_task')}
                  </MenuItem>
                </>
              ) : null}
            </>
          ) : null}
        </PointMenu>
      ) : null}
      {filing ? <FolderPicker filing={{ ...filing, inbox: everyInbox.find((i) => i.key === filing.inbox.key) ?? filing.inbox }} onLabel={label} onFolder={toFolder} onClose={() => setFiling(null)} /> : null}
      {snoozing === 'pick' && now ? <SnoozeDialog until={now.snoozed} onSnooze={does.snooze} onClose={() => setSnoozing(null)} /> : null}
      {toTask ? (
        <ToTaskDialog
          from={{ kind: 'mail', id: toTask.id }}
          title={toTask.title ?? ''}
          body={taskBody(toTask)}
          about={[toTask.from ? t('mail.sender', { name: people([toTask.from]) }) : '', toTask.title || t('mail.no_subject')].filter(Boolean).join(' · ')}
          onClose={() => setToTask(null)}
        />
      ) : null}
      {compose ? <Composer key={compose.n} target={compose.target} senders={senders} onClose={() => setCompose(null)} /> : null}
    </Screen>
  )
}

/** 목록 머리 아래 한 줄: 찾는 곳 · 거른 조건 · 안 읽은 수 */
function Strip({ children }: { children: React.ReactNode }) {
  return <div className="mx-4 flex min-h-8 shrink-0 flex-wrap items-center gap-1.5 border-b border-line pb-1 text-meta text-ink2">{children}</div>
}

/** 켜고 끄는 메뉴 항목 */
function CheckItem({ on, children, onSelect }: { on: boolean; children: React.ReactNode; onSelect: () => void }) {
  return (
    <MenuItem role="menuitemcheckbox" aria-checked={on} onSelect={onSelect}>
      <Check className={cn(!on && 'invisible')} />
      {children}
    </MenuItem>
  )
}

/** 칸이 좁아 메일함 목록이 없을 때, 목록 제목을 눌러 메일함을 고른다 */
function BoxPicker({ title, children }: { title: string; children: React.ReactNode }) {
  const [open, setOpen] = React.useState(false)
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button type="button" data-testid="mail-box-picker" className="tap-target -ml-1 flex min-w-0 cursor-default items-center gap-1 rounded-md px-1 text-sub font-semibold text-ink hover:bg-hover">
          <span className="truncate">{title}</span>
          <ChevronDown className="size-3.5 shrink-0 text-ink2" />
        </button>
      </PopoverTrigger>
      <PopoverContent
        className="w-pane-xs p-0"
        onClick={(e) => {
          if (e.target instanceof Element && e.target.closest('button:not([aria-expanded])')) setOpen(false)
        }}
      >
        {children}
      </PopoverContent>
    </Popover>
  )
}

/** 보낼 수 있는 연결이 없거나 모두 꺼져 있다 */
function NoSender({ senders }: { senders: MailAccount[] }) {
  const t = useT()
  return (
    <div className="flex items-center gap-3 border-b border-line bg-panel px-4 py-2">
      <p className="min-w-0 flex-1 text-sub text-ink">{senders.length ? t('mail.send_off') : t('mail.no_connection')}</p>
      <Button size="sm" onClick={() => go(CONNECTIONS)}>
        {t('mail.open_connections')}
      </Button>
    </div>
  )
}
