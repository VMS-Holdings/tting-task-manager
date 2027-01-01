// 플러그인 목록: 숏폼이 도는 세로 칸, 분야 · 카테고리 · 지원 앱 · 설치 여부 필터. 찾는 것이 없으면 그 자리에서 요청을 적는다
import { Badge, Button, type ButtonProps, EmptyState, FilterChip, Segmented, Select, Skeleton, Switch } from '@tting-task-manager/ui'
import { Puzzle } from 'lucide-react'
import * as React from 'react'
import { tKey, useT } from '../../i18n'
import { useInView } from '../../parts/in-view'
import { CoverCard } from '../../parts/store'
import { AppTile } from '../../shell/AppTile'
import { useLatest } from '../../shell/data'
import { go } from '../../shell/nav'
import { Installing, type usePluginActions } from './actions'
import { iconOf } from './icons'
import { appsOf, byName, categoryOf, type Entry, filterEntries, installState, mixed, nearEntries, NO_FILTER, placeOf, type PluginDomain, type PluginFilter, shelvesOf } from './model'
import { PluginRequestBand, PluginRequestForm } from './PluginRequest'
import { CardShort, Reel, useReel } from './PluginShort'
import { tileColor } from './tile'

type Actions = ReturnType<typeof usePluginActions>

export const categoryName = (e: Pick<Entry, 'category'>): string => tKey(`plugins.category.${categoryOf(e)}`)

/** 소개 꾸러미는 처음 볼 때 서버가 받는다. 소개가 없거나 받지 못했으면 null, 받는 중이면 undefined */
export function usePluginAbout(entry: Entry, near = true) {
  const has = !!entry.catalog?.about
  const got = useLatest('plugins.about', { id: entry.id }, { skip: !has || !near })
  return !has || got.error ? null : got.data
}

export function PluginIcon({ entry, name, large }: { entry: Entry; name: string | undefined; large?: boolean }) {
  const Icon = iconOf(name)
  return (
    <AppTile color={tileColor(entry)} size={large ? 'lg' : 'md'}>
      <Icon />
    </AppTile>
  )
}

/** 설치 단추. 누르면 권한 창이 뜨기까지(꾸러미 정보를 받는 동안) 진행 중으로 보인다 */
export function InstallButton({ entry, actions, label, ...look }: { entry: Entry; actions: Actions; label: string } & Pick<ButtonProps, 'size' | 'variant' | 'className'>) {
  const t = useT()
  const state = installState(entry, actions.busy)
  return (
    <Button {...look} disabled={state !== 'ready'} aria-busy={state === 'installing' || undefined} onClick={() => void actions.install(entry)} data-testid="plugin-install">
      {state === 'installing' ? <Installing /> : state === 'ready' ? label : unavailableText(entry, t)}
    </Button>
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

function PluginCard({ entry, actions }: { entry: Entry; actions: Actions }) {
  const t = useT()
  const p = entry.installed
  const at = React.useRef<HTMLDivElement>(null)
  const near = useInView(at, { margin: '600px 0px' })
  const about = usePluginAbout(entry, near)
  const { point } = useReel()
  const on = () => point(entry.key)
  const off = () => point(null)
  return (
    <CoverCard
      ref={at}
      ratio="aspect-[9/16]"
      data-plugin={entry.key}
      aria-label={entry.name}
      cover={<CardShort entry={entry} about={about} near={near} />}
      onOpen={() => go({ screen: 'plugins', key: entry.key })}
      onPointerEnter={on}
      onPointerLeave={off}
      onFocus={on}
      onBlur={off}
    >
      <div className="flex flex-1 flex-col p-3.5">
        <p className="truncate text-meta text-ink2">{categoryName(entry)}</p>
        <div className="mt-0.5 flex items-center gap-1.5">
          <span className="truncate text-heading font-semibold text-ink">{entry.name}</span>
          {p?.update ? <Badge tone="accent">{t('plugins.update_badge')}</Badge> : null}
          {p?.delisted ? <Badge tone="warn">{t('plugins.delisted')}</Badge> : null}
        </div>
        <p className="mt-0.5 line-clamp-2 text-sub text-ink2">{entry.description}</p>
        <div className="mt-auto flex items-end justify-between gap-3 pt-3">
          <div className="min-w-0 text-meta text-ink2">
            {entry.from ? <p className="truncate">{placeOf(entry.from)}</p> : null}
            <p data-testid="plugin-apps">{appsText(entry, t)}</p>
          </div>
          <div className="flex h-8 shrink-0 items-center" onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}>
            {p ? (
              <Switch checked={!!p.enabled} disabled={actions.busy === entry.key || p.dev} onCheckedChange={(v) => void actions.toggle(entry.id, v)} aria-label={t('plugins.enabled')} />
            ) : (
              <InstallButton entry={entry} actions={actions} label={t('plugins.install')} />
            )}
          </div>
        </div>
      </div>
    </CoverCard>
  )
}

/** 세로 칸의 격자. `auto` 면 보이는 첫 칸의 영상이 저절로 돈다 */
export function PluginGrid({ entries, actions, active, auto }: { entries: Entry[]; actions: Actions; active: boolean; auto?: boolean }) {
  return (
    <Reel order={entries.map((e) => e.key)} active={active} auto={auto}>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-4">
        {entries.map((e) => (
          <PluginCard key={e.key} entry={e} actions={actions} />
        ))}
      </div>
    </Reel>
  )
}

export function GridSkeleton() {
  return (
    <div aria-hidden className="grid grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-4">
      {Array.from({ length: 4 }, (_, i) => (
        <Skeleton key={i} className="aspect-[9/19] rounded-xl" />
      ))}
    </div>
  )
}

const DOMAINS: PluginFilter['domain'][] = ['all', 'personal', 'business']
const STATES: PluginFilter['state'][] = ['all', 'installed', 'new']
const NEAR = 4

interface Shelf {
  entries: Entry[]
  actions: Actions
  active: boolean
  filter: PluginFilter
  onFilter: (f: PluginFilter) => void
  /** 저장소 목록을 받았다. 받지 못했으면 찾는 것이 없는지 알 수 없어 요청으로 넘기지 않는다 */
  known: boolean
}

export function PluginShelf({ entries, actions, active, filter: f, onFilter, known }: Shelf) {
  const t = useT()
  const set = (part: Partial<PluginFilter>) => onFilter({ ...f, ...part })
  const q = f.q.trim()
  const found = filterEntries(entries, f, categoryName)
  const shelves = shelvesOf(found)
  const category = shelves.some((s) => s.category === f.category) ? f.category : null
  const picked = shelves.filter((s) => !category || s.category === category)
  const shown = q ? byName(picked.flatMap((s) => s.entries), q) : mixed(picked)
  const apps = [...new Set(entries.flatMap(appsOf))].sort()
  const hidden = shown.length ? 0 : filterEntries(entries, { ...NO_FILTER, q }, categoryName).length
  const wanted = known && !!q && !shown.length && !hidden
  const near = wanted ? nearEntries(entries, q, categoryName, NEAR) : []
  return (
    <>
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Segmented<PluginDomain | 'all'>
            aria-label={t('plugins.domain_label')}
            value={f.domain}
            onChange={(domain) => set({ domain, category: null })}
            options={DOMAINS.map((d) => ({ value: d, label: t(`plugins.domain.${d}`) }))}
          />
          <div className="ml-auto flex flex-wrap items-center gap-2">
            {apps.length > 1 ? (
              <Select
                size="sm"
                className="w-auto"
                aria-label={t('plugins.info.apps')}
                value={f.app}
                onValueChange={(app) => set({ app })}
                options={[{ value: 'all', label: t('plugins.any_app') }, ...apps.map((a) => ({ value: a, label: a }))]}
              />
            ) : null}
            <Select
              size="sm"
              className="w-auto"
              aria-label={t('plugins.state_label')}
              value={f.state}
              onValueChange={(state) => set({ state: state as PluginFilter['state'] })}
              options={STATES.map((s) => ({ value: s, label: t(`plugins.state.${s}`) }))}
            />
          </div>
        </div>
        {shelves.length > 1 ? (
          <div role="group" aria-label={t('plugins.category_label')} className="flex flex-wrap gap-1.5">
            {shelves.map((s) => (
              <FilterChip key={s.category} active={category === s.category} count={s.entries.length} onClick={() => set({ category: category === s.category ? null : s.category })}>
                {categoryName(s)}
              </FilterChip>
            ))}
          </div>
        ) : null}
      </div>
      <p role="status" className="sr-only">
        {q && shown.length ? t('plugins.results', { q, n: shown.length }) : wanted ? t('plugins.none_title', { q }) : null}
      </p>
      {q && shown.length ? <h2 className="text-heading font-semibold text-ink">{t('plugins.results', { q, n: shown.length })}</h2> : null}
      {shown.length ? <PluginGrid entries={shown} actions={actions} active={active} auto /> : null}
      {wanted ? (
        <section className="mx-auto flex w-full max-w-page-read flex-col gap-4 py-4" data-testid="plugin-none">
          <div>
            <h2 className="text-title font-semibold text-ink">{t('plugins.none_title', { q })}</h2>
            <p className="mt-1 text-body text-ink2">{t('plugins.none_hint')}</p>
          </div>
          <PluginRequestForm asked={q} />
        </section>
      ) : shown.length ? null : (
        <EmptyState
          icon={<Puzzle />}
          title={t(hidden || !q ? 'plugins.none_filtered' : 'plugins.empty')}
          action={
            entries.length && (hidden || !q) ? (
              <Button onClick={() => onFilter({ ...NO_FILTER, q: f.q })}>{t('plugins.clear_filter', { n: hidden || entries.length })}</Button>
            ) : undefined
          }
        />
      )}
      {near.length ? (
        <section className="flex flex-col gap-3">
          <h2 className="text-heading font-semibold text-ink">{t('plugins.near')}</h2>
          <PluginGrid entries={near} actions={actions} active={active} />
        </section>
      ) : null}
      {wanted ? null : <PluginRequestBand />}
    </>
  )
}
