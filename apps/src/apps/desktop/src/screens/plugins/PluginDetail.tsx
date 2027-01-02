// 플러그인 상세. 설치 전: 숏폼과 그림 · 설치 단추 → 따라다니는 줄 → 그림으로 이어지는 상품 설명 → 정보 → 비슷한 플러그인. 설치한 뒤: 온보딩(사용 방법) · 소개 · 변경 사항 · 설정 탭, 온보딩이 먼저다.
import { AlertDialog, Badge, Banner, Button, CopyBlock, ErrorLine, KeyValue, ListRow, ScrollArea, SkeletonList, Switch, Tabs, TabsContent, TabsList, TabsTrigger, cn } from '@tting-task-manager/ui'
import { BookOpen, PanelsTopLeft } from 'lucide-react'
import * as React from 'react'
import type { AboutCard, McpClient, PluginAbout } from '../../api-types'
import { useT } from '../../i18n'
import { useInView } from '../../parts/in-view'
import { BackTo, HowSteps, StoreSection } from '../../parts/store'
import { copyText } from '../../shell/clipboard'
import { go, replace } from '../../shell/nav'
import { pluginRoute } from '../../shell/views'
import { formatBytes } from '../skills/format'
import { PermissionList, type usePluginActions } from './actions'
import { categoryOf, type Entry, placeOf } from './model'
import { hasSettings, PluginSettings } from './PluginSettings'
import { appsText, categoryName, InstallButton, PluginGrid, PluginIcon, usePluginAbout } from './PluginShelf'
import { BigShort } from './PluginShort'
import { PluginStory, ShotButton, useZoom } from './PluginStory'
import { PluginChanges, UpdateBanner } from './PluginUpdate'

type Actions = ReturnType<typeof usePluginActions>

const CLIENTS: McpClient[] = ['claude', 'codex', 'gemini', 'generic']
/** 숏폼 옆에 세우는 그림의 수 */
const BESIDE = 3
const ALIKE = 4

interface Detail {
  entry: Entry
  /** 비슷한 플러그인을 고르는 목록 */
  entries: Entry[]
  tab?: string
  actions: Actions
  active: boolean
  repo?: string
  onSaved: () => void
}

export function PluginDetail({ entry, entries, tab, actions, active, repo, onSaved }: Detail) {
  const t = useT()
  const p = entry.installed
  const about = usePluginAbout(entry)
  const steps = about?.steps ?? []
  const icon = about?.icon
  const openTab = (to: string) => replace({ screen: 'plugins', key: entry.key, tab: to })
  const tabs = [steps.length ? 'onboarding' : null, 'about', entry.from?.file ? null : 'changes', p && hasSettings(p) ? 'settings' : null].filter(Boolean)
  const open = tab && tabs.includes(tab) ? tab : tabs[0]!
  const root = React.useRef<HTMLDivElement>(null)
  const alike = entries.filter((e) => e.key !== entry.key && !e.installed && categoryOf(e) === categoryOf(entry)).slice(0, ALIKE)
  return (
    <ScrollArea className="flex-1" viewportRef={root}>
      <div className="@container mx-auto flex w-full max-w-page-full flex-col gap-6 px-screen-x pt-4 pb-16">
        <BackTo label={t('plugins.title')} onClick={() => go({ screen: 'plugins' })} />
        {!p && about ? (
          <Product entry={entry} about={about} icon={icon} actions={actions} repo={repo} root={root} />
        ) : (
          <>
            <Head entry={entry} icon={icon} actions={actions} />
            {p?.delisted ? <Banner tone="warn">{t(p.delisted === 'security' ? 'plugins.delisted_security' : 'plugins.delisted_note')}</Banner> : null}
            {p ? <UpdateBanner p={p} actions={actions} onChanges={open === 'changes' || p.broken ? undefined : () => openTab('changes')} /> : null}
            {p?.error ? <ErrorLine>{p.error}</ErrorLine> : null}
            {about === undefined ? (
              <SkeletonList rows={6} />
            ) : p && !p.broken ? (
              <Tabs value={open} onValueChange={openTab}>
                <TabsList>
                  {steps.length ? <TabsTrigger value="onboarding">{t('plugins.onboarding')}</TabsTrigger> : null}
                  <TabsTrigger value="about">{t('plugins.about')}</TabsTrigger>
                  {tabs.includes('changes') ? <TabsTrigger value="changes">{t('plugins.changes')}</TabsTrigger> : null}
                  {tabs.includes('settings') ? <TabsTrigger value="settings">{t('plugins.settings')}</TabsTrigger> : null}
                </TabsList>
                <TabsContent value="onboarding" className="pt-6" data-testid="plugin-onboarding">
                  <HowSteps items={steps.map(({ image, title, body }) => ({ picture: { plugin: entry.id, name: image }, title, body }))} />
                </TabsContent>
                <TabsContent value="about" className="flex flex-col gap-12 pt-6">
                  {about ? <About entry={entry} about={about} /> : null}
                  <Inside p={p} />
                  <Info entry={entry} repo={repo} />
                </TabsContent>
                <TabsContent value="changes" className="pt-6" data-testid="plugin-changes">
                  <PluginChanges id={entry.id} />
                </TabsContent>
                <TabsContent value="settings" className="pt-6" data-testid="plugin-settings">
                  <PluginSettings p={p} onSaved={onSaved} />
                </TabsContent>
              </Tabs>
            ) : (
              <Info entry={entry} repo={repo} />
            )}
          </>
        )}
        {!p && alike.length ? (
          <section className="mt-10 flex flex-col gap-4">
            <h3 className="text-heading font-semibold text-ink">{t('plugins.alike')}</h3>
            <PluginGrid entries={alike} actions={actions} active={active} />
          </section>
        ) : null}
      </div>
    </ScrollArea>
  )
}

/** 그림마다 한 번. 창 크기로 볼 때 이 순서로 넘긴다 */
const picturesOf = (a: PluginAbout): AboutCard[] => [...new Map([...a.good, ...a.screens, ...a.steps].map((c) => [c.image, c])).values()]

function About({ entry, about }: { entry: Entry; about: PluginAbout }) {
  const t = useT()
  const [zoom, large] = useZoom(entry, picturesOf(about), t('plugins.sect_screens'))
  return (
    <>
      <PluginStory entry={entry} about={about} zoom={zoom} steps={false} />
      {large}
    </>
  )
}

/** 설치하기 전의 상품 화면 */
function Product({ entry, about, icon, actions, repo, root }: { entry: Entry; about: PluginAbout; icon: string | undefined; actions: Actions; repo?: string; root: React.RefObject<HTMLDivElement | null> }) {
  const t = useT()
  const pictures = picturesOf(about)
  const [zoom, large] = useZoom(entry, pictures, t('plugins.sect_screens'))
  const beside = [...about.screens, ...pictures.filter((c) => !about.screens.includes(c))].slice(0, BESIDE)
  const more = pictures.length - beside.length
  const buy = React.useRef<HTMLDivElement>(null)
  const buyShown = useInView(buy)
  const c = entry.catalog
  const parts = [
    { id: 'story', label: t('plugins.nav_story') },
    about.steps.length ? { id: 'steps', label: t('plugins.sect_steps') } : null,
    about.flow ? { id: 'flow', label: t('plugins.sect_flow') } : null,
    { id: 'info', label: t('plugins.section_info') },
  ].filter((x) => x !== null)
  return (
    <>
      <div className="grid grid-cols-1 gap-8 @3xl:grid-cols-[minmax(0,4fr)_minmax(0,3fr)]">
        <div className="grid grid-cols-[minmax(0,300fr)_minmax(0,276fr)] gap-2" data-testid="plugin-media">
          <div className="aspect-[9/16] overflow-hidden rounded-xl border border-line bg-muted">
            <BigShort entry={entry} about={about} />
          </div>
          <div className="relative">
            <div className="absolute inset-0 grid auto-rows-fr gap-2">
              {beside.map((card, i) => (
                <ShotButton key={card.image} entry={entry} card={card} zoom={zoom} className="h-full min-h-0 rounded-xl">
                  {more > 0 && i === beside.length - 1 ? (
                    <span className="absolute right-2 bottom-2 rounded-full border border-line bg-panel px-2.5 py-1 text-meta font-semibold text-ink shadow-card">{t('plugins.more_pictures', { n: more })}</span>
                  ) : null}
                </ShotButton>
              ))}
            </div>
          </div>
        </div>
        <div className="flex min-w-0 flex-col gap-5">
          <div className="flex items-center gap-3">
            <PluginIcon entry={entry} name={icon} />
            <p className="text-sub text-ink2">{categoryName(entry)}</p>
          </div>
          <div>
            <h2 className="text-headline font-bold text-balance text-ink">{entry.name}</h2>
            <p className="mt-2 text-heading text-pretty text-ink2">{entry.description}</p>
          </div>
          <KeyValue
            className="border-y border-line py-4"
            rows={[
              { k: t('plugins.info.apps'), v: appsText(entry, t) || '—' },
              { k: t('plugins.info.publisher'), v: placeOf(entry.from) ?? c?.publisher ?? '—' },
              { k: t('plugins.info.version'), v: [c?.latest, c?.size ? formatBytes(c.size) : null].filter(Boolean).join(' · ') || '—' },
              { k: t('plugins.info.permissions'), v: t('plugins.info.permissions_later') },
            ]}
          />
          <div ref={buy}>
            <InstallButton size="lg" variant="primary" className="w-full" entry={entry} actions={actions} label={t('plugins.install')} />
          </div>
        </div>
      </div>
      <PartNav root={root} parts={parts}>
        {buyShown ? null : <InstallButton size="sm" variant="primary" entry={entry} actions={actions} label={t('plugins.install')} />}
      </PartNav>
      <PluginStory entry={entry} about={about} zoom={zoom} />
      <div data-part="info" className="mx-auto mt-6 w-full max-w-page-read">
        <Info entry={entry} repo={repo} />
      </div>
      {large}
    </>
  )
}

/** 따라다니는 줄 아래로 띄우는 간격 (px) */
const BELOW_NAV = 64

/** 스크롤해도 맨 위에 남는 줄. 누르면 그 자리로 간다 */
function PartNav({ root, parts, children }: { root: React.RefObject<HTMLDivElement | null>; parts: { id: string; label: string }[]; children: React.ReactNode }) {
  const t = useT()
  const [at, setAt] = React.useState(parts[0]!.id)
  const ids = parts.map((x) => x.id).join(' ')
  const topOf = (el: HTMLElement, id: string) => (el.querySelector(`[data-part="${id}"]`)?.getBoundingClientRect().top ?? Infinity) - el.getBoundingClientRect().top
  React.useEffect(() => {
    const el = root.current
    if (!el) return
    const see = () => {
      const all = ids.split(' ')
      const bottom = el.scrollTop + el.clientHeight >= el.scrollHeight - 1
      setAt((bottom && el.scrollTop ? all.at(-1) : all.findLast((id) => topOf(el, id) <= BELOW_NAV + 1)) ?? all[0]!)
    }
    see()
    el.addEventListener('scroll', see, { passive: true })
    return () => el.removeEventListener('scroll', see)
  }, [root, ids])
  return (
    <nav aria-label={t('plugins.nav')} className="sticky top-0 z-10 -mx-screen-x flex items-center gap-5 border-b border-line bg-bg px-screen-x">
      {parts.map((x) => (
        <button
          key={x.id}
          type="button"
          aria-current={at === x.id || undefined}
          onClick={() => {
            const el = root.current
            el?.scrollTo({ top: el.scrollTop + topOf(el, x.id) - BELOW_NAV })
          }}
          className={cn('-mb-px border-b-2 py-3 text-sub font-medium whitespace-nowrap transition-colors', at === x.id ? 'border-ink text-ink' : 'border-transparent text-ink2 hover:text-ink')}
        >
          {x.label}
        </button>
      ))}
      <div className="ml-auto">{children}</div>
    </nav>
  )
}

function Head({ entry, icon, actions }: { entry: Entry; icon: string | undefined; actions: Actions }) {
  const t = useT()
  const p = entry.installed
  const [confirmRemove, setConfirmRemove] = React.useState(false)
  const latest = entry.catalog?.latest
  const busy = actions.busy === entry.key
  const facts = [placeOf(entry.from) ?? p?.publisher ?? entry.catalog?.publisher, categoryName(entry), p?.version ?? latest, p || !entry.catalog?.size ? null : formatBytes(entry.catalog.size)].filter(Boolean)
  return (
    <div className="flex flex-wrap items-center gap-4">
      <PluginIcon entry={entry} name={icon} large />
      <div className="min-w-0 flex-1 basis-72">
        <h2 className="text-title font-semibold text-ink">{entry.name}</h2>
        <p className="mt-0.5 text-body text-ink2">{entry.description}</p>
        <p className="mt-1 text-meta text-ink2 tabular-nums">{facts.join(' · ')}</p>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        {p ? (
          <>
            {!p.dev ? (
              <Button variant="ghost" disabled={busy} onClick={() => setConfirmRemove(true)}>
                {t('plugins.remove')}
              </Button>
            ) : null}
            {p.enabled && p.ui ? (
              <Button variant="primary" onClick={() => go(pluginRoute(entry.id))}>
                {t('plugins.open')}
              </Button>
            ) : null}
            <Switch checked={!!p.enabled} disabled={busy || p.dev} onCheckedChange={(on) => void actions.toggle(entry.id, on)} aria-label={t('plugins.enabled')} />
          </>
        ) : (
          <InstallButton variant="primary" entry={entry} actions={actions} label={t('plugins.install')} />
        )}
      </div>
      <AlertDialog
        open={confirmRemove}
        onOpenChange={setConfirmRemove}
        title={t('plugins.remove_title', { name: entry.name })}
        description={t('plugins.remove_description')}
        confirmLabel={t('plugins.remove')}
        cancelLabel={t('common.cancel')}
        danger
        onConfirm={() => void actions.remove(entry.id).then(() => go({ screen: 'plugins' }))}
      />
    </div>
  )
}

function Inside({ p }: { p: NonNullable<Entry['installed']> }) {
  const t = useT()
  if (!p.menu && !p.skills?.length && !p.mcp) return null
  return (
    <StoreSection title={t('plugins.sect_inside')}>
      <div className="divide-y divide-line rounded-lg border border-line">
        {p.menu ? <ListRow leading={<PanelsTopLeft className="size-4 text-ink2" />} title={p.menu.label} meta={<Badge>{t('plugins.kind_screen')}</Badge>} interactive={false} /> : null}
        {(p.skills ?? []).map((s) => (
          <ListRow key={s} leading={<BookOpen className="size-4 text-ink2" />} title={s} meta={<Badge>{t('plugins.kind_skill')}</Badge>} interactive={false} />
        ))}
      </div>
      {p.mcp ? <McpCommands commands={p.mcp.commands} /> : null}
    </StoreSection>
  )
}

function Info({ entry, repo }: { entry: Entry; repo?: string }) {
  const t = useT()
  const p = entry.installed
  return (
    <StoreSection title={t('plugins.section_info')}>
      <KeyValue
        rows={[
          ...(entry.from ? [] : [{ k: t('plugins.info.publisher'), v: p?.publisher ?? entry.catalog?.publisher ?? '—' }]),
          { k: t('plugins.info.version'), v: p?.version ?? entry.catalog?.latest ?? '—' },
          { k: t('plugins.size'), v: entry.catalog?.size ? formatBytes(entry.catalog.size) : '—' },
          { k: t('plugins.info.apps'), v: appsText(entry, t) || '—' },
          { k: t('plugins.info.platforms'), v: (p?.platforms ?? entry.catalog?.platforms ?? []).join(' · ') || '—' },
          { k: t('plugins.info.permissions'), v: p ? <PermissionList permissions={p.permissions} requires={p.requires} /> : t('plugins.info.permissions_later') },
          entry.from?.file ? { k: t('plugins.info.file'), v: entry.from.file } : { k: t('plugins.info.repository'), v: entry.from?.repo ?? repo ?? '—' },
        ]}
      />
    </StoreSection>
  )
}

function McpCommands({ commands }: { commands: Record<McpClient, string> }) {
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
