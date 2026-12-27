// 내 컴퓨터: 같은 계정으로 로그인한 다른 컴퓨터의 할 일과 대화를 보고 이어 간다. 일은 그 컴퓨터가 하고, 여기에는 아무것도 저장하지 않는다.
import { EmptyState, ErrorLine, ListRow, ResizeHandle, ScrollArea, Section, Split, SplitPanel, Status } from '@tting-task-manager/ui'
import { Monitor, MonitorOff, MousePointerClick } from 'lucide-react'
import { call } from '../../api'
import type { Computer } from '../../api-types'
import { useT } from '../../i18n'
import { Screen } from '../../parts/screen'
import { computerName, platformName, readComputers, REOPEN_MS, useComputers } from '../../shell/computers'
import { computerRoute, go, type ScreenProps } from '../../shell/nav'
import { OnComputer, usePulse } from '../../shell/on-computer'
import { AwayChat, AwayTask } from './AwayRoom'
import { WorkList } from './WorkList'

/** 그 컴퓨터의 이벤트는 2분 동안 이어진다 (`remote.follow`) */
const FOLLOW_MS = 60_000
const LIST_WIDTH = 320
const LIST_MIN = 240
const LIST_MAX = 640

export function ComputersScreen({ route, active }: ScreenProps) {
  const t = useT()
  const { items, error, loaded } = useComputers()
  usePulse(() => readComputers(REOPEN_MS), FOLLOW_MS, active)
  const chosen = items.find((c) => c.id === route.key) ?? items.find((c) => c.online) ?? items[0]
  return (
    <Screen title={t('computers.title')}>
      {error ? (
        <ErrorLine className="mx-4 mt-3" onRetry={() => readComputers()} retryLabel={t('common.retry')}>
          {error}
        </ErrorLine>
      ) : null}
      {chosen ? (
        <Split storageKey="computers" className="min-h-0 flex-1">
          <SplitPanel id="list" defaultSize={LIST_WIDTH} minSize={LIST_MIN} maxSize={LIST_MAX} groupResizeBehavior="preserve-pixel-size">
            <ScrollArea className="h-full">
              <div className="flex flex-col gap-4 p-3">
                <ComputerRows items={items} chosen={chosen.id} />
                {chosen.online ? (
                  <OnComputer.Provider key={chosen.id} value={chosen.id}>
                    <WorkList computer={chosen.id} route={route} active={active} />
                  </OnComputer.Provider>
                ) : null}
              </div>
            </ScrollArea>
          </SplitPanel>
          <ResizeHandle label={t('chat.resize')} />
          <SplitPanel id="main" minSize={320}>
            {chosen.online ? (
              <OnComputer.Provider key={chosen.id} value={chosen.id}>
                <Room computer={chosen} route={route} active={active} />
              </OnComputer.Provider>
            ) : (
              <EmptyState className="h-full" icon={<MonitorOff />} title={t('computers.off_title')} description={t('computers.off_hint')} />
            )}
          </SplitPanel>
        </Split>
      ) : loaded && !error ? (
        <EmptyState className="flex-1" icon={<Monitor />} title={t('computers.none')} description={t('computers.none_hint')} />
      ) : null}
    </Screen>
  )
}

function ComputerRows({ items, chosen }: { items: Computer[]; chosen: string }) {
  const t = useT()
  return (
    <Section title={t('computers.list')}>
      {items.map((c) => (
        <ListRow
          key={c.id}
          size="sm"
          data-testid="computer-row"
          leading={c.online ? <Monitor className="size-4 text-ink2" /> : <MonitorOff className="size-4 text-ink2" />}
          title={computerName(c)}
          subtitle={platformName(c.platform)}
          meta={<Status tone={c.online ? 'ok' : 'idle'} label={t(c.online ? 'computers.on' : 'computers.off')} />}
          selected={c.id === chosen}
          onClick={() => go(computerRoute(c.id))}
        />
      ))}
    </Section>
  )
}

function Room({ computer, route, active }: { computer: Computer; route: ScreenProps['route']; active: boolean }) {
  const t = useT()
  usePulse(() => void call('remote.follow', { computer: computer.id }).catch((e: unknown) => console.debug('[remote.follow]', e)), FOLLOW_MS, active)
  const name = computerName(computer)
  // 주소에 컴퓨터가 없으면 고른 것도 없다
  const here = route.key === computer.id
  if (here && route.task) return <AwayTask key={route.task} computer={computer.id} name={name} taskRef={route.task} run={route.run} active={active} />
  if (here && route.session) return <AwayChat key={route.session} computer={computer.id} name={name} session={route.session} active={active} />
  return <EmptyState className="h-full" icon={<MousePointerClick />} title={t('computers.pick')} />
}
