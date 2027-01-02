// 할 일 방에서 떼어 낸 창: Run 하나 또는 결과물 하나. 다른 화면으로 가는 것은 앱 창에 맡긴다.
import { Button, EmptyState, PaneHead, SkeletonList, Toaster, TooltipProvider } from '@tting-task-manager/ui'
import { FileX, PanelLeftOpen } from 'lucide-react'
import * as React from 'react'
import { inTauri } from '../api'
import { useT } from '../i18n'
import { OutputView } from '../parts/preview/OutputView'
import { RunBench } from '../screens/rooms/RunBench'
import { runNames } from '../screens/rooms/runs'
import { NO_OUTPUTS, NO_RUNS, useTaskRoom } from '../screens/rooms/TaskChat'
import { SettingsProvider } from '../screens/settings/useSettings'
import { CliReadyProvider } from './CliReady'
import { useServerEvent } from './data'
import { ErrorHelp, type ErrorHelpAsk } from './error-help'
import { CLI_SETUP, outputRoute, taskRoute } from './nav'
import { onCallBack, openInApp, type PopTarget } from './pop'
import { answerScreen, useTellScreen } from './screen-ask'
import { useTheme } from './theme'
import { handleZoomKey } from './zoom-app'

async function closeWindow(): Promise<void> {
  if (!inTauri) return window.close()
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  await getCurrentWindow().close()
}

function setTitle(title: string): void {
  document.title = title
  if (inTauri) void import('@tauri-apps/api/window').then(({ getCurrentWindow }) => getCurrentWindow().setTitle(title))
}

const setupInApp = () => void openInApp(CLI_SETUP)

export function PopWindow({ at }: { at: PopTarget }) {
  const { theme } = useTheme()
  const home = React.useMemo(() => (at.run ? taskRoute(at.task, at.run) : outputRoute(at.task, at.out!)), [at])
  useTellScreen(home)
  useServerEvent((e) => {
    if (e.kind === 'screen_ask') void answerScreen(e.data)
  })
  React.useEffect(() => {
    const onKey = (e: KeyboardEvent) => void handleZoomKey(e)
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])
  const goBack = React.useCallback(() => void openInApp(home).then(closeWindow), [home])
  React.useEffect(() => onCallBack(at, goBack), [at, goBack])
  const help = async (ask: ErrorHelpAsk) => {
    await openInApp(home)
    await openInApp({ error_help: ask })
  }
  return (
    <TooltipProvider>
      <ErrorHelp onHelp={(ask) => void help(ask)}>
        <SettingsProvider>
          <CliReadyProvider onSetup={setupInApp}>
            <main data-testid="pop-window" data-screen={home.screen} className="h-screen w-screen overflow-hidden bg-bg text-ink">
              <Content at={at} onReturn={goBack} />
            </main>
          </CliReadyProvider>
        </SettingsProvider>
        <Toaster theme={theme} />
      </ErrorHelp>
    </TooltipProvider>
  )
}

function Content({ at, onReturn }: { at: PopTarget; onReturn: () => void }) {
  const t = useT()
  const { detail, runs, outputs } = useTaskRoom(at.task, true)
  const list = runs.data?.items ?? NO_RUNS
  const items = outputs.data?.items ?? NO_OUTPUTS
  const names = React.useMemo(() => runNames(list), [list])
  const run = list.find((r) => r.id === at.run)
  const output = React.useMemo(() => items.filter((p) => p.id === at.out), [items, at.out])
  const task = detail.data?.item.title ?? at.task
  const what = run ? names.get(run.id) : output[0]?.name
  React.useEffect(() => {
    if (what) setTitle(`${what} — ${task}`)
  }, [what, task])

  const tools = (
    <Button size="sm" onClick={onReturn} data-testid="pop-return">
      <PanelLeftOpen />
      {t('chat.pop_return')}
    </Button>
  )
  if (run) return <RunBench taskRef={at.task} runs={list} run={run} outputs={items} active reload={runs.reload} tools={tools} onRun={() => {}} alone={{ title: task, onGone: () => void closeWindow() }} />
  if (output.length)
    return (
      <div className="flex h-full min-h-0 flex-col">
        <PaneHead title={task} actions={tools} />
        <div className="min-h-0 flex-1">
          <OutputView task={at.task} items={output} value={at.out!} onChange={() => {}} runs={list} active showMaker widens={false} />
        </div>
      </div>
    )
  if (at.run ? !runs.data : !outputs.data) return <SkeletonList className="p-4" rows={8} />
  return <EmptyState className="h-full" icon={<FileX />} title={t('chat.pop_gone')} action={tools} />
}
