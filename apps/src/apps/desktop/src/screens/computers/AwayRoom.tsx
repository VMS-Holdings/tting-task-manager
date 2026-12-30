// 다른 컴퓨터의 할 일 하나 또는 대화 하나. 기록은 이 컴퓨터의 대화와 같은 부품으로 그린다. 그쪽 파일과 단계의 자세한 내용은 여기서 열지 않는다
import { AlertDialog, Button, ErrorLine, Markdown, PaneHead, Segmented, Status, toast } from '@tting-task-manager/ui'
import { Check, Monitor, Square } from 'lucide-react'
import * as React from 'react'
import { openUrl } from '../../api'
import type { Run } from '../../api-types'
import { useT } from '../../i18n'
import { providerName } from '../../parts/providers'
import { LiveBadge, StatusIcon } from '../../parts/task'
import { useAct, useLatest } from '../../shell/data'
import { computerRoute, go } from '../../shell/nav'
import { callOn, usePulse } from '../../shell/on-computer'
import { lastReport, resultPlace } from '../rooms/blocks'
import { ChatPane } from '../rooms/ChatPane'
import { runLive, runNames, runStateLabel, runTone, stopError, waitingKind } from '../rooms/runs'
import { AwayComposer } from '../rooms/RoomComposer'
import { hasResult, PastResult, RunResult } from '../rooms/RunResult'
import { type SessionView, useSession } from '../rooms/useSession'

/** 그 컴퓨터는 지켜보는 대화의 글과 단계를 2분 동안 보낸다 */
const WATCH_MS = 60_000
const CHAT = 'chat'

interface Place {
  computer: string
  /** 컴퓨터 이름 */
  name: string
  active: boolean
}

function useWatched(computer: string, session: string | null, active: boolean): SessionView {
  const watch = () => {
    if (session) void callOn(null, 'remote.call', { computer, method: 'remote.watch', params: { session } }).catch((e: unknown) => console.debug('[remote.watch]', e))
  }
  usePulse(watch, WATCH_MS, active && !!session)
  return useSession(session, active)
}

function Where({ name }: { name: string }) {
  return (
    <span className="inline-flex min-w-0 items-center gap-1.5 text-meta text-ink2 [&_svg]:size-3.5" data-testid="away-where">
      <Monitor />
      <span className="truncate">{name}</span>
    </span>
  )
}

export function AwayChat({ computer, name, session, active }: Place & { session: string }) {
  const t = useT()
  const act = useAct()
  const view = useWatched(computer, session, active)
  return (
    <div className="flex h-full min-h-0 flex-col">
      <PaneHead title={view.session?.title ?? t('chat.untitled')} actions={<Where name={name} />} />
      <div className="mx-auto min-h-0 w-full max-w-page flex-1">
        <ChatPane session={session} view={view} docked />
      </div>
      <AwayComposer
        draft={`away:${computer}:${session}`}
        view={view}
        placeholder={t('chat.placeholder')}
        send={(text) => act('chat.send', { session, text })}
        stop={() => void act('chat.stop', { session })}
      />
    </div>
  )
}

export function AwayTask({ computer, name, taskRef, run: picked, active }: Place & { taskRef: string; run?: string }) {
  const t = useT()
  const item = useLatest('app.item', { ref: taskRef }, { active, scopes: ['tasks'] })
  const runs = useLatest('runs.list', { task: taskRef }, { active, scopes: ['runs', 'tasks'] })
  const rooms = useLatest('chat.rooms', { task: taskRef }, { active, scopes: ['chat'] })
  const all = React.useMemo(() => [...(runs.data?.items ?? [])].sort((a, b) => a.started_at.localeCompare(b.started_at)), [runs.data])
  const names = React.useMemo(() => runNames(all), [all])
  const run = all.find((r) => r.id === picked)
  const chat = rooms.data?.items.find((s) => s.kind === 'app')?.id ?? null
  const it = item.data?.item
  const failed = item.error ?? runs.error ?? rooms.error
  const reload = () => {
    item.reload()
    runs.reload()
    rooms.reload()
  }
  return (
    <div className="flex h-full min-h-0 flex-col">
      <PaneHead leading={it ? <StatusIcon status={it.status} /> : undefined} title={it?.title ?? taskRef} actions={<Where name={name} />} />
      {failed ? (
        <ErrorLine className="mx-4 mt-3" onRetry={reload} retryLabel={t('common.retry')}>
          {failed}
        </ErrorLine>
      ) : null}
      {it?.body || all.length ? (
        <div className="flex shrink-0 flex-col gap-3 border-b border-line px-4 py-3">
          {it?.body ? (
            <div className="max-h-40 overflow-y-auto" data-testid="away-body">
              <Markdown compact onLink={(h) => void openUrl(h)}>
                {it.body}
              </Markdown>
            </div>
          ) : null}
          {all.length ? (
            <div className="no-scrollbar overflow-x-auto">
              <Segmented
                aria-label={t('chat.runs')}
                value={run?.id ?? CHAT}
                onChange={(v) => go(computerRoute(computer, { task: taskRef, run: v === CHAT ? undefined : v }))}
                options={[{ value: CHAT, label: t('chat.task_chat') }, ...all.map((r) => ({ value: r.id, label: names.get(r.id) ?? r.id }))]}
              />
            </div>
          ) : null}
        </div>
      ) : null}
      {run ? (
        <RunRoom key={run.id} computer={computer} run={run} active={active} reload={reload} />
      ) : (
        <TaskRoom key={chat ?? CHAT} computer={computer} taskRef={taskRef} session={chat} ready={!!rooms.data} active={active} reload={rooms.reload} />
      )}
    </div>
  )
}

function TaskRoom({ computer, taskRef, session, ready, active, reload }: Omit<Place, 'name'> & { taskRef: string; session: string | null; ready: boolean; reload: () => void }) {
  const t = useT()
  const act = useAct()
  const view = useWatched(computer, session, active)
  const send = async (text: string) => {
    const to = session ?? (await act('chat.create', { task: taskRef }))?.id
    const said = to ? await act('chat.send', { session: to, text }) : undefined
    if (to && !session) reload()
    return said
  }
  return (
    <>
      <div className="min-h-0 flex-1">{ready ? <ChatPane session={session} view={view} docked emptyTitle={t('chat.task_chat_empty')} /> : null}</div>
      <AwayComposer draft={`away:${computer}:${taskRef}`} view={view} disabled={!ready} placeholder={t('chat.task_chat_placeholder')} send={send} stop={session ? () => void act('chat.stop', { session }) : undefined} />
    </>
  )
}

function RunRoom({ computer, run, active, reload }: Omit<Place, 'name'> & { run: Run; reload: () => void }) {
  const t = useT()
  const act = useAct()
  const view = useWatched(computer, run.session_id, active)
  const [discard, setDiscard] = React.useState(false)
  const asked = waitingKind(run)
  const live = runLive(run.state)
  const state = runStateLabel(run.state)
  const stopped = stopError(run)
  const report = React.useMemo(() => lastReport(view.messages), [view.messages])
  const place = React.useMemo(() => resultPlace(view.messages), [view.messages])
  // 기록은 뒤의 몇 줄만 온다. 결과 확인을 기다리면 보고한 줄이 안 왔어도 지난 결과가 아니다
  const past = hasResult(run) && (live || (place.past && asked !== 'result'))
  const refresh = () => {
    reload()
    view.reload()
  }
  const decide = async (method: 'runs.accept' | 'runs.discard' | 'runs.stop', done: string) => {
    if ((await act(method, { run: run.id })) === undefined) return
    toast(done, { level: 'ok' })
    refresh()
  }
  const stop = live ? () => void decide('runs.stop', t('chat.stopped')) : undefined
  return (
    <>
      <div className="flex min-h-10 shrink-0 items-center gap-2 border-b border-line px-4 py-1.5">
        {state ? <Status tone={runTone(run.state)} pulse={live} label={state} /> : null}
        <LiveBadge kind={view.approvals.length ? 'approval' : asked} />
        <span className="flex-1" />
        {stop ? (
          <Button size="sm" variant="ghost" onClick={stop}>
            <Square />
            {t('chat.stop_run')}
          </Button>
        ) : null}
        {asked === 'result' ? (
          <>
            <Button size="sm" variant="ghost" onClick={() => setDiscard(true)}>
              {t('chat.discard')}
            </Button>
            <Button size="sm" variant="primary" onClick={() => void decide('runs.accept', t('chat.accepted'))}>
              <Check />
              {t('chat.accept')}
            </Button>
          </>
        ) : null}
      </div>
      {stopped ? <ErrorLine className="mx-4 mt-3">{run.sign_in ? t('shell.sign_in_expired_away', { cli: providerName(run.sign_in) }) : stopped}</ErrorLine> : null}
      <div className="min-h-0 flex-1">
        <ChatPane
          session={run.session_id}
          view={view}
          live={live}
          docked
          after={hasResult(run) && !past && !view.loading ? <RunResult run={run} report={report} onReplied={refresh} /> : undefined}
          outputs={past ? [{ id: 'past-result', seq: place.seq }] : undefined}
          renderOutput={() => <PastResult run={run} report={report} />}
        />
      </div>
      <AwayComposer
        draft={`away:${computer}:${run.id}`}
        view={view}
        placeholder={t('chat.run_placeholder')}
        send={(text) => act('runs.reply', { run: run.id, text }).then((r) => (reload(), r))}
        stop={stop}
      />
      <AlertDialog
        open={discard}
        onOpenChange={setDiscard}
        title={t('chat.discard_title')}
        description={t('chat.discard_body')}
        confirmLabel={t('chat.discard')}
        cancelLabel={t('common.cancel')}
        danger
        onConfirm={() => void decide('runs.discard', t('chat.discarded'))}
      />
    </>
  )
}
