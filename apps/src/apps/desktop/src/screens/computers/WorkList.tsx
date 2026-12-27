// 다른 컴퓨터의 왼쪽 목록: 내 차례 · 진행 중 · 할 일 · 최근 대화. 글을 치면 그 컴퓨터의 할 일에서 찾는다
import { Button, EmptyState, ErrorLine, Input, ListRow, Section, SkeletonList } from '@tting-task-manager/ui'
import { ListChecks, Search } from 'lucide-react'
import * as React from 'react'
import type { Item, Session, TurnItem } from '../../api-types'
import { ago, useT } from '../../i18n'
import { changesLive } from '../../parts/live'
import { LiveBadge, TaskRow } from '../../parts/task'
import { isLive, turnDetail, turnTitle } from '../../parts/turn'
import { type Latest, useLatest, useServerEvent } from '../../shell/data'
import { useDebounced } from '../../shell/debounce'
import { computerRoute, go, type Route } from '../../shell/nav'
import { chatOn, paced } from '../../shell/on-computer'
import { type At, liveAt, roomAt, turnAt, working } from './targets'

const PAGE = 20
const TASKS = 100
const SEARCH_MS = 400
/** 목록 넷이 한꺼번에 다시 읽히므로 방보다 드물게 읽는다 */
const LIST_GAP_MS = 10_000

export function WorkList({ computer, route, active }: { computer: string; route: Route; active: boolean }) {
  const t = useT()
  const [typed, setTyped] = React.useState('')
  const q = useDebounced(typed.trim(), SEARCH_MS)
  const list = { active, awayGapMs: LIST_GAP_MS }
  const turns = useLatest('app.my_turn', {}, { ...list, scopes: ['tasks', 'runs', 'outputs', 'accounts', 'notices', 'chat'] })
  const live = useLatest('runs.live', {}, { ...list, scopes: ['tasks', 'runs', 'chat'] })
  const tasks = useLatest('app.tasks', q ? { q, limit: TASKS } : { status: 'open', limit: TASKS }, { ...list, scopes: ['tasks'] })
  const rooms = useLatest('chat.rooms', {}, { ...list, scopes: ['chat'] })

  const reload = React.useRef(() => {})
  reload.current = () => {
    turns.reload()
    live.reload()
  }
  const soon = React.useMemo(() => paced(() => reload.current(), 300, LIST_GAP_MS), [])
  React.useEffect(() => () => soon.cancel(), [soon])
  useServerEvent((e) => {
    const c = active ? chatOn(computer, e) : null
    if (c && changesLive({ kind: 'chat', data: c })) soon()
  })

  const open = (at: At) => go(computerRoute(computer, at))
  const here = (at: At | null) => !!at && route.key === computer && (at.task ? at.task === route.task : at.session === route.session)
  const hereRun = (at: At | null) => here(at) && at?.run === route.run
  return (
    <>
      <Input icon={<Search />} value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={t('computers.search')} aria-label={t('computers.search')} />
      {q ? null : (
        <>
          <Rows
            title={t('computers.my_turn')}
            of={turns}
            hideEmpty
            row={(i: TurnItem) => {
              const at = turnAt(i)
              return (
                <ListRow
                  key={i.subject}
                  size="sm"
                  title={turnTitle(i)}
                  subtitle={isLive(i.kind) ? turnDetail(i) : `${t('computers.check_there')} · ${turnDetail(i)}`}
                  meta={isLive(i.kind) ? <LiveBadge kind={i.kind} /> : undefined}
                  interactive={!!at}
                  selected={hereRun(at)}
                  onClick={at ? () => open(at) : undefined}
                />
              )
            }}
          />
          <Rows
            title={t('computers.working')}
            of={live}
            pick={working}
            hideEmpty
            row={(l) => {
              const at = liveAt(l)
              return <ListRow key={l.run ?? l.session ?? l.ref} size="sm" title={l.title ?? t('chat.untitled')} meta={<LiveBadge kind={l.kind} />} selected={hereRun(at)} onClick={at ? () => open(at) : undefined} />
            }}
          />
        </>
      )}
      <Rows
        title={t(q ? 'computers.found' : 'computers.tasks')}
        of={tasks}
        empty={t(q ? 'computers.found_none' : 'computers.tasks_none')}
        row={(i: Item) => <TaskRow key={i.ref} size="sm" item={i} note={i.project} trail={ago(i.updated_at)} selected={here({ task: i.ref })} onClick={() => open({ task: i.ref })} />}
      />
      {q ? null : (
        <Rows
          title={t('computers.chats')}
          of={rooms}
          hideEmpty
          row={(s: Session) => <ListRow key={s.id} size="sm" title={s.task_title ?? s.title ?? t('chat.untitled')} meta={ago(s.last_at)} selected={here(roomAt(s))} onClick={() => open(roomAt(s))} />}
        />
      )}
    </>
  )
}

function Rows<T>({
  title,
  of,
  pick,
  row,
  empty,
  hideEmpty,
}: {
  title: string
  of: Latest<{ items: T[] }>
  pick?: (items: T[]) => T[]
  row: (item: T) => React.ReactNode
  empty?: string
  hideEmpty?: boolean
}) {
  const t = useT()
  const [shown, setShown] = React.useState(PAGE)
  const items = of.data && (pick ? pick(of.data.items) : of.data.items)
  if (hideEmpty && !of.error && !items?.length) return null
  return (
    <Section title={title} count={items?.length}>
      {of.error ? (
        <ErrorLine onRetry={of.reload} retryLabel={t('common.retry')}>
          {of.error}
        </ErrorLine>
      ) : null}
      {!items && !of.error ? <SkeletonList rows={4} /> : null}
      {items?.length === 0 ? <EmptyState compact icon={<ListChecks />} title={empty} /> : null}
      {items?.slice(0, shown).map(row)}
      {items && items.length > shown ? (
        <Button size="sm" variant="ghost" className="self-start" onClick={() => setShown((n) => n + PAGE)}>
          {t('computers.more')}
        </Button>
      ) : null}
    </Section>
  )
}
