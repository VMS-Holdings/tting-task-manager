// 플러그인 화면: 플러그인 · 스킬 전환, 표지가 있는 두 열 격자, 칸을 누르면 상세(route.key). 받는 곳 설정은 머리의 단추, 플러그인별 설정은 상세에 있다.
import {
  Badge,
  Banner,
  Button,
  type ButtonProps,
  CopyBlock,
  Dialog,
  DialogContent,
  EmptyState,
  ErrorLine,
  FilterChip,
  IconButton,
  Input,
  ListRow,
  ScrollArea,
  SkeletonList,
  Switch,
  Tabs,
  TabsList,
  TabsTrigger,
  type TileColor,
  cn,
} from '@tting-task-manager/ui'
import { BookOpen, ChartCandlestick, Hand, Headset, type LucideIcon, Newspaper, Plus, Puzzle, RefreshCw, Search, Store } from 'lucide-react'
import { CoverCard, StorePicture } from '../../parts/store'
import * as React from 'react'
import { Screen } from '../../parts/screen'
import type { McpClient, PluginItem } from '../../api-types'
import { tKey, useT } from '../../i18n'
import { copyText } from '../../shell/clipboard'
import { AppTile } from '../../shell/AppTile'
import { act, useLatest } from '../../shell/data'
import { go, type ScreenProps } from '../../shell/nav'
import { Installing, usePluginActions } from './actions'
import { appsOf, categoriesOf, categoryOf, type Entry, installState, matchEntry, placeOf } from './model'
import { PluginDetail } from './PluginDetail'
import { SourceSettings } from './PluginSettings'
import { PluginSources } from './PluginSources'
import { PluginSections } from './sections'
import { usePluginData } from './usePluginData'

const CLIENTS: McpClient[] = ['claude', 'codex', 'gemini', 'generic']

export default function PluginsScreen({ route, active }: ScreenProps) {
  const t = useT()
  const { list, catalog, reload, entries } = usePluginData(active)
  const actions = usePluginActions(reload)
  const [tab, setTab] = React.useState<'plugins' | 'skills'>('plugins')
  const [q, setQ] = React.useState('')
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
  const shown = entries.filter((e) => matchEntry(e, q))
  const reg = catalog.data?.registry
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
        <PluginDetail key={selected.key} entry={selected} tab={route.tab} actions={actions} repo={catalog.data?.registry.repo} onSaved={list.reload} />
      ) : (
        <ScrollArea className="flex-1">
          <div className="mx-auto flex w-full max-w-page-wide flex-col gap-5 px-screen-x py-6">
            <Input icon={<Search />} value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('plugins.search')} aria-label={t('plugins.search')} />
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
            {!list.data && list.loading ? <SkeletonList rows={4} /> : null}
            {tab === 'plugins' ? (
              <PluginList entries={shown} actions={actions} />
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

function PluginList({ entries, actions }: { entries: Entry[]; actions: ReturnType<typeof usePluginActions> }) {
  const t = useT()
  const [picked, setPicked] = React.useState<string | null>(null)
  const categories = categoriesOf(entries)
  // 찾는 말을 바꿔 고른 카테고리가 없어지면 전체를 보인다
  const category = categories.some((c) => c.category === picked) ? picked : null
  if (!entries.length) return <EmptyState icon={<Puzzle />} title={t('plugins.empty')} />
  return (
    <>
      {categories.length > 1 ? (
        <div role="group" aria-label={t('plugins.category_label')} className="flex flex-wrap gap-1.5" data-testid="plugin-categories">
          {categories.map((c) => (
            <FilterChip key={c.category} active={category === c.category} count={c.count} onClick={() => setPicked(category === c.category ? null : c.category)}>
              {tKey(`plugins.category.${c.category}`)}
            </FilterChip>
          ))}
        </div>
      ) : null}
      <div className="grid grid-cols-1 gap-5 md:grid-cols-2">
        {entries
          .filter((e) => !category || categoryOf(e) === category)
          .map((e) => (
            <PluginCard key={e.key} entry={e} actions={actions} />
          ))}
      </div>
    </>
  )
}

const ICONS: Record<string, LucideIcon> = { headset: Headset, newspaper: Newspaper, chart: ChartCandlestick, hand: Hand, store: Store }

/** 소개 꾸러미는 처음 볼 때 서버가 받는다. 소개가 없는 플러그인은 부르지 않는다 */
export const usePluginAbout = (entry: Entry) => useLatest('plugins.about', { id: entry.id }, { skip: !entry.catalog?.about })

export function PluginIcon({ name, color, large }: { name: string | undefined; color?: TileColor | null; large?: boolean }) {
  const Icon = ICONS[name ?? ''] ?? Puzzle
  return (
    <AppTile color={color} size={large ? 'lg' : 'md'}>
      <Icon />
    </AppTile>
  )
}

/** 설치 단추. 누르면 권한 창이 뜨기까지(꾸러미 정보를 받는 동안) 진행 중으로 보인다 */
export function InstallButton({ entry, actions, label, size, variant }: { entry: Entry; actions: ReturnType<typeof usePluginActions>; label: string } & Pick<ButtonProps, 'size' | 'variant'>) {
  const t = useT()
  const state = installState(entry, actions.busy)
  return (
    <Button size={size} variant={variant} disabled={state !== 'ready'} aria-busy={state === 'installing' || undefined} onClick={() => void actions.install(entry)} data-testid="plugin-install">
      {state === 'installing' ? <Installing /> : state === 'ready' ? label : unavailableText(entry, t)}
    </Button>
  )
}

function PluginCard({ entry, actions }: { entry: Entry; actions: ReturnType<typeof usePluginActions> }) {
  const t = useT()
  const p = entry.installed
  const about = usePluginAbout(entry)
  const plain = (
    <div className="flex size-full items-center justify-center text-ink2">
      <Puzzle className="size-10" />
    </div>
  )
  return (
    <CoverCard
      ratio="aspect-[16/10]"
      data-plugin={entry.key}
      cover={about.data ? <StorePicture of={{ plugin: entry.id, name: 'cover' }} fallback={plain} /> : about.loading ? null : plain}
      onOpen={() => go({ screen: 'plugins', key: entry.key })}
    >
      <div className="flex flex-1 items-start gap-3 p-4">
        <PluginIcon name={about.data?.icon} color={p?.tile} />
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            <span className="truncate text-heading font-semibold text-ink">{entry.name}</span>
            {p?.update ? <Badge tone="accent">{t('plugins.update_badge')}</Badge> : null}
            {p?.delisted ? <Badge tone="warn">{t('plugins.delisted')}</Badge> : null}
          </div>
          <p className="mt-0.5 line-clamp-2 text-sub text-ink2">{entry.description}</p>
          {entry.from ? <p className="mt-1 truncate text-meta text-ink2">{placeOf(entry.from)}</p> : null}
          <p className="mt-1 text-meta text-ink2" data-testid="plugin-apps">
            {appsText(entry, t)}
          </p>
        </div>
        <div className="flex h-10 shrink-0 items-center" onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}>
          {p ? (
            <Switch checked={!!p.enabled} disabled={actions.busy === entry.key || p.dev} onCheckedChange={(on) => void actions.toggle(entry.id, on)} aria-label={t('plugins.enabled')} />
          ) : (
            <InstallButton entry={entry} actions={actions} label={t('plugins.install')} />
          )}
        </div>
      </div>
    </CoverCard>
  )
}

export function McpCommands({ commands }: { commands: Record<McpClient, string> }) {
  const t = useT()
  const [client, setClient] = React.useState<McpClient>('claude')
  return (
    <div className="flex flex-col gap-2">
      <Tabs value={client} onValueChange={(v) => setClient(v as McpClient)}>
        <TabsList variant="segment">
          {CLIENTS.map((c) => (
            <TabsTrigger key={c} value={c}>
              {t(`plugins.client.${c}`)}
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
      <CopyBlock
        text={commands[client]}
        actions={
          <Button size="sm" variant="ghost" onClick={() => void copyText(commands[client])}>
            {t('common.copy')}
          </Button>
        }
      />
    </div>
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

/** 되는 앱: 하나뿐이면 「tting-task-manager 전용」 */
export function appsText(entry: Entry, t: ReturnType<typeof useT>): string {
  const [app, ...more] = appsOf(entry)
  if (!app) return ''
  return more.length ? [app, ...more].join(' · ') : t('plugins.only_app', { app })
}

/** 못 까는 까닭: 앱이 낮으면 필요한 버전, 다른 앱의 것이거나 올린 묶음이 없으면 그 사실, 아니면 이 컴퓨터용 판 없음 */
function unavailableText(entry: Entry, t: ReturnType<typeof useT>): string {
  const c = entry.catalog
  if (c?.unavailable === 'no_build') return t('plugins.no_build')
  if (c?.unavailable === 'other_app') return t('plugins.other_app')
  return c?.unavailable === 'app_version' && c.min_app_version ? t('plugins.needs_app', { version: c.min_app_version }) : t('plugins.unavailable')
}
