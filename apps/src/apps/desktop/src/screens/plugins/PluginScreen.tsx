// 플러그인 화면: 셸이 그리는 제목 줄(플러그인이 제 것을 그리면 없다) 아래, 플러그인마다 따로인 출처의 iframe 과 postMessage 다리.
import { EmptyState, ErrorLine, SkeletonList } from '@tting-task-manager/ui'
import { Puzzle } from 'lucide-react'
import * as React from 'react'
import { fixtureMode } from '../../api'
import { useT } from '../../i18n'
import { PluginFrame } from '../../parts/plugin-frame'
import { Screen } from '../../parts/screen'
import { useLatest } from '../../shell/data'
import { type ScreenProps } from '../../shell/nav'

export default function PluginScreen({ route, active }: ScreenProps) {
  const t = useT()
  const id = route.key ?? ''
  // `at` 은 이 플러그인이 알린 제 안의 자리다
  const frameRoute = React.useMemo(() => ({ screen: 'plugin', key: id, ...(route.at ? { at: route.at } : {}) }), [id, route.at])
  const frame = useLatest('plugins.frame', { id }, { active, skip: !id, scopes: ['plugins', 'settings'] })
  // 다른 플러그인으로 옮기면 새 정보가 올 때까지 앞 칸이 남는다. 그 칸에 새 자리를 주면 보던 자리를 잃는다
  const own = React.useRef(frameRoute)
  if (frame.data?.id === id) own.current = frameRoute
  const body = !id ? (
    <EmptyState icon={<Puzzle />} title={t('plugins.frame_missing')} />
  ) : frame.error ? (
    <ErrorLine className="p-6" onRetry={frame.reload} retryLabel={t('common.retry')}>
      {frame.error}
    </ErrorLine>
  ) : !frame.data ? (
    <SkeletonList className="p-6" rows={3} />
  ) : fixtureMode ? (
    <EmptyState icon={<Puzzle />} title={frame.data.name} description={t('plugins.frame_fixture')} />
  ) : (
    <PluginFrame key={frame.data.id} info={frame.data} active={active} route={own.current} places />
  )
  if (frame.data?.header === 'own' && !frame.error)
    return (
      <div data-screen-frame className="flex h-full min-h-0 flex-1 flex-col">
        {body}
      </div>
    )
  return (
    <Screen title={frame.data?.name ?? t('shell.nav_plugins')}>
      {body}
    </Screen>
  )
}
