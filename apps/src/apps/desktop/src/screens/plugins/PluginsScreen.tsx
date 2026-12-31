// 플러그인 화면: 플러그인 · 스킬 전환, 검색 칸, 숏폼 목록(PluginShelf), 칸을 누르면 상세(route.key). 받는 곳 설정은 머리의 단추, 플러그인별 설정은 상세에 있다.
import { Banner, Button, Dialog, DialogContent, EmptyState, ErrorLine, IconButton, Input, ListRow, ScrollArea, SkeletonList, Tabs, TabsList, TabsTrigger, cn } from '@tting-task-manager/ui'
import { BookOpen, Plus, RefreshCw, Search } from 'lucide-react'
import * as React from 'react'
import { Screen } from '../../parts/screen'
import type { PluginItem } from '../../api-types'
import { tKey, useT } from '../../i18n'
import { act } from '../../shell/data'
import { useDebounced } from '../../shell/debounce'
import { go, type ScreenProps } from '../../shell/nav'
import { usePluginActions } from './actions'
import { NO_FILTER, type PluginFilter } from './model'
import { PluginDetail } from './PluginDetail'
import { SourceSettings } from './PluginSettings'
import { GridSkeleton, PluginShelf } from './PluginShelf'
import { PluginSources } from './PluginSources'
import { PluginSections } from './sections'
import { usePluginData } from './usePluginData'

/** 한글을 치는 중간의 글자로 찾지 않게 한다 */
const SEARCH_DELAY_MS = 250

export default function PluginsScreen({ route, active }: ScreenProps) {
  const t = useT()
  const { list, catalog, reload, entries } = usePluginData(active)
  const actions = usePluginActions(reload)
  const [tab, setTab] = React.useState<'plugins' | 'skills'>('plugins')
  const [filter, setFilter] = React.useState<PluginFilter>(NO_FILTER)
  const { q } = filter
  const setQ = (to: string) => setFilter((f) => ({ ...f, q: to }))
  const settled = useDebounced(q, SEARCH_DELAY_MS)
  const scrolled = React.useRef(0)
  // 상세에서 돌아오면 보던 자리에서 이어 본다
  const keepScroll = React.useCallback((el: HTMLDivElement | null) => {
    if (!el) return
    el.scrollTop = scrolled.current
    el.addEventListener('scroll', () => (scrolled.current = el.scrollTop), { passive: true })
  }, [])
  const [refreshing, setRefreshing] = React.useState(false)
  const [adding, setAdding] = React.useState(false)
  // 추가 창에서 설치하거나 연결 화면으로 가면 창을 닫는다
  React.useEffect(() => setAdding(false), [route.key, active])

  const refresh = async () => {
    setRefreshing(true)
    const r = await act('plugins.catalog', { refresh: true })
    if (r) catalog.set(r)
    list.reload()
    setRefreshing(false)
  }

  const selected = route.key ? entries.find((e) => e.key === route.key) : undefined
  const detail = !!(route.key && selected)
  const needle = q.trim().toLowerCase()
  const reg = catalog.data?.registry
  const waiting = !entries.length && (list.loading || catalog.loading)
  return (
    <Screen
      title={t(detail || tab === 'plugins' ? 'plugins.title' : 'plugins.skills_title')}
      description={detail ? undefined : t(tab === 'plugins' ? 'plugins.description' : 'plugins.skills_description')}
      actions={
        detail ? undefined : (
          <>
            <IconButton label={t('plugins.refresh')} onClick={() => void refresh()} disabled={refreshing}>
              <RefreshCw className={cn(refreshing && 'animate-spin')} />
            </IconButton>
            <SourceSettings />
            <Button size="sm" onClick={() => setAdding(true)} data-testid="plugin-add">
              <Plus />
              {t('plugins.add')}
            </Button>
            <PluginSections at="plugins" />
          </>
        )
      }
      lead={
        detail ? undefined : (
          <Tabs value={tab} onValueChange={(v) => setTab(v === 'skills' ? 'skills' : 'plugins')}>
            <TabsList variant="segment">
              <TabsTrigger value="plugins">{t('plugins.tab_plugins')}</TabsTrigger>
              <TabsTrigger value="skills">{t('plugins.tab_skills')}</TabsTrigger>
            </TabsList>
          </Tabs>
        )
      }
    >
      {selected && detail ? (
        <PluginDetail key={selected.key} entry={selected} entries={entries} tab={route.tab} actions={actions} active={active} repo={catalog.data?.registry.repo} onSaved={list.reload} />
      ) : (
        <ScrollArea className="flex-1" viewportRef={keepScroll}>
          <div className="mx-auto flex w-full max-w-page-full flex-col gap-5 px-screen-x py-6">
            <Input icon={<Search />} type="search" className="h-10 text-body" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('plugins.search')} aria-label={t('plugins.search')} />
            {list.data?.dev ? <Banner tone="warn">{t('plugins.dev_banner')}</Banner> : null}
            {reg?.stale ? <Banner tone="warn">{t('plugins.registry_stale')}</Banner> : null}
            {reg?.error ? (
              <ErrorLine onRetry={() => void refresh()} retryLabel={t('common.retry')}>
                {reg.error.key ? tKey(reg.error.key, reg.error.vars) : reg.error.message}
              </ErrorLine>
            ) : null}
            {list.error ? (
              <ErrorLine onRetry={reload} retryLabel={t('common.retry')}>
                {list.error}
              </ErrorLine>
            ) : null}
            {tab === 'plugins' ? (
              waiting ? (
                <GridSkeleton />
              ) : (
                <PluginShelf entries={entries} actions={actions} active={active} filter={{ ...filter, q: settled }} onFilter={(f) => setFilter({ ...f, q })} known={!!catalog.data?.items.length} />
              )
            ) : !list.data && list.loading ? (
              <SkeletonList rows={4} />
            ) : (
              <SkillList items={(list.data?.items ?? []).filter((p) => !needle || p.name.toLowerCase().includes(needle))} />
            )}
          </div>
        </ScrollArea>
      )}
      {actions.dialog}
      <Dialog open={adding} onOpenChange={setAdding}>
        <DialogContent title={t('plugins.add')} closeLabel={t('plugins.close')} width="lg" data-testid="plugin-add-dialog">
          <div className="flex flex-col gap-6">
            <PluginSources />
          </div>
        </DialogContent>
      </Dialog>
    </Screen>
  )
}

function SkillList({ items }: { items: PluginItem[] }) {
  const t = useT()
  const rows = items.flatMap((p) => (p.skills ?? []).map((s) => ({ skill: s, plugin: p })))
  if (!rows.length) return <EmptyState icon={<BookOpen />} title={t('plugins.skills_empty')} />
  return (
    <div className="divide-y divide-line rounded-lg border border-line bg-panel">
      {rows.map((r) => (
        <ListRow
          key={`${r.plugin.id}/${r.skill}`}
          leading={<BookOpen className="size-4 text-ink2" />}
          title={r.skill}
          subtitle={r.plugin.name}
          onClick={() => go({ screen: 'plugins', key: r.plugin.id })}
        />
      ))}
    </div>
  )
}
