// 플러그인 · 마켓플레이스가 같이 쓰는 소개 부품: 그림 · 목록 칸 · 소개 영상 · 화면 갤러리 · 크게 보기 · 사용 방법 · 작동 흐름
import { Badge, Button, Card, Dialog, DialogContent, IconButton, cn } from '@tting-task-manager/ui'
import { ArrowDown, ArrowLeft, ArrowRight, ChevronLeft, ChevronRight, Play } from 'lucide-react'
import * as React from 'react'
import { call } from '../api'
import type { AboutStep } from '../api-types'
import { useLang, useT } from '../i18n'
import { useTheme } from '../shell/theme'

/** 그림 하나: 주소(tting 상품)이거나 플러그인 소개 꾸러미 안의 이름(밝은 것 · 어두운 것 두 장)이다 */
export type Picture = { url: string } | { plugin: string; name: string }

export interface PictureCard {
  picture: Picture
  title: string
  body?: string
}

const pluginPictures = new Map<string, Promise<string>>()

function loadPluginPicture(lang: string, id: string, name: string): Promise<string> {
  const key = `${lang}/${id}/${name}`
  let found = pluginPictures.get(key)
  if (!found) {
    found = call('plugins.about_image', { id, name }).then((r) => r.url)
    found.catch(() => pluginPictures.delete(key))
    pluginPictures.set(key, found)
  }
  return found
}

/** 앱의 테마와 다른 바탕에 놓는 그림: 그 바탕의 테마로 찍은 것을 쓴다 */
export const PictureTheme = React.createContext<'light' | 'dark' | null>(null)

/** 아직 받는 중이면 undefined, 받지 못했으면 null */
function usePictureUrl(p: Picture): string | null | undefined {
  const lang = useLang()
  const app = useTheme().theme
  const theme = React.useContext(PictureTheme) ?? app
  const direct = 'url' in p ? p.url : null
  const [id, name] = 'plugin' in p ? [p.plugin, `${p.name}-${theme}`] : [null, '']
  const [url, setUrl] = React.useState<string | null>()
  React.useEffect(() => {
    if (id === null) return
    let live = true
    loadPluginPicture(lang, id, name).then(
      (u) => live && setUrl(u),
      () => live && setUrl(null),
    )
    return () => {
      live = false
    }
  }, [lang, id, name])
  return direct ?? url
}

export function StorePicture({ of, alt = '', className, fallback = null }: { of: Picture; alt?: string; className?: string; fallback?: React.ReactNode }) {
  const url = usePictureUrl(of)
  const [broken, setBroken] = React.useState<string | null>(null)
  if (url === null || (url && broken === url)) return fallback
  if (!url) return null
  return <img src={url} alt={alt} loading="lazy" draggable={false} onError={() => setBroken(url)} className={cn('block size-full object-cover object-top', className)} />
}

/** 그림이 들어가는 칸. 받는 동안에도 자리를 지킨다 */
function Frame({ ratio = 'aspect-[16/10]', className, children }: { ratio?: string; className?: string; children: React.ReactNode }) {
  return <div className={cn('overflow-hidden rounded-lg border border-line bg-muted', ratio, className)}>{children}</div>
}

/** 목록 칸 하나: 위는 표지, 아래는 이름과 할 일 */
export function CoverCard({ cover, ratio, onOpen, children, ...p }: { cover: React.ReactNode; ratio: string; onOpen: () => void; children: React.ReactNode } & Omit<React.ComponentProps<'div'>, 'children'>) {
  return (
    <Card
      interactive
      role="button"
      tabIndex={0}
      onClick={onOpen}
      onKeyDown={(e) => e.key === 'Enter' && e.target === e.currentTarget && onOpen()}
      className="group flex min-w-0 flex-col overflow-hidden rounded-xl"
      {...p}
    >
      <div className={cn('w-full overflow-hidden border-b border-line bg-muted', ratio)}>
        <div className="size-full transition-transform duration-300 group-hover:scale-[1.02] motion-reduce:transition-none">{cover}</div>
      </div>
      {children}
    </Card>
  )
}

export function BackTo({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <div className="-ml-2">
      <Button size="sm" variant="ghost" onClick={onClick}>
        <ArrowLeft />
        {label}
      </Button>
    </div>
  )
}

/** 상세 페이지의 한 단락 */
export function StoreSection({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex min-w-0 flex-col gap-4">
      <h3 className="text-heading font-semibold text-ink">{title}</h3>
      {children}
    </section>
  )
}

const SHORTS_AT_ONCE = 2
let shortsNow = 0
const shortsWaiting: (() => void)[] = []

/** 영상 하나가 2MB 안팎이라 한 번에 둘씩만 받는다. 차례가 오기 전에 칸이 사라졌으면 받지 않는다 */
async function loadShort(id: string, gone: () => boolean): Promise<{ type: string; data: string } | null> {
  if (shortsNow >= SHORTS_AT_ONCE) await new Promise<void>((go) => shortsWaiting.push(go))
  if (gone()) {
    shortsWaiting.shift()?.()
    return null
  }
  shortsNow += 1
  try {
    return await call('plugins.about_short', { id })
  } finally {
    shortsNow -= 1
    shortsWaiting.shift()?.()
  }
}

/** 영상 주소. 받는 중이면 undefined, 없거나 받지 못했으면 null. CSP 가 data: 영상을 막아 blob 으로 만든다 */
export function useShortUrl(plugin: string | null): string | null | undefined {
  const lang = useLang()
  const [url, setUrl] = React.useState<string | null | undefined>(plugin ? undefined : null)
  React.useEffect(() => {
    if (!plugin) return setUrl(null)
    let made: string | null = null
    let live = true
    setUrl(undefined)
    loadShort(plugin, () => !live).then(
      (short) => {
        if (!live || !short) return
        made = URL.createObjectURL(new Blob([Uint8Array.from(atob(short.data), (c) => c.charCodeAt(0))], { type: short.type }))
        setUrl(made)
      },
      () => live && setUrl(null),
    )
    return () => {
      live = false
      // 화면에서 떼기 전에 거두면 영상이 읽다가 오류를 낸다
      const old = made
      if (old) setTimeout(() => URL.revokeObjectURL(old), 1000)
    }
  }, [lang, plugin])
  return url
}

/** 소리 없이 저절로 되풀이되고 누르면 멈춘다. 움직임을 줄이라고 한 컴퓨터에서는 눌러야 돈다 */
export function ShortVideo({ url, onBroken }: { url: string; onBroken: () => void }) {
  const t = useT()
  const video = React.useRef<HTMLVideoElement>(null)
  const [playing, setPlaying] = React.useState(false)
  const [still] = React.useState(() => window.matchMedia('(prefers-reduced-motion: reduce)').matches)
  const toggle = () => {
    const v = video.current
    if (v) void (v.paused ? v.play().catch(() => {}) : v.pause())
  }
  return (
    <button type="button" onClick={toggle} aria-label={t(playing ? 'store.pause' : 'store.play')} className="relative block size-full">
      <video ref={video} src={url} muted loop playsInline autoPlay={!still} onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)} onError={onBroken} className="size-full object-cover" />
      {playing ? null : (
        <span aria-hidden className="absolute inset-0 m-auto flex size-12 items-center justify-center rounded-full border border-line bg-panel text-ink shadow-card [&_svg]:size-5">
          <Play />
        </span>
      )}
    </button>
  )
}

const ARROW = 'absolute top-1/2 -translate-y-1/2 rounded-full border border-line bg-panel opacity-0 shadow-card transition-opacity group-hover/shot:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100'

export interface Shot {
  picture: Picture
  title?: string
  body?: string
}

function Arrows({ move }: { move: (by: number) => void }) {
  const t = useT()
  return (
    <>
      <IconButton label={t('store.prev')} onClick={() => move(-1)} className={cn(ARROW, 'left-3')}>
        <ChevronLeft />
      </IconButton>
      <IconButton label={t('store.next')} onClick={() => move(1)} className={cn(ARROW, 'right-3')}>
        <ChevronRight />
      </IconButton>
    </>
  )
}

const arrowKeys = (move: (by: number) => void) => (e: React.KeyboardEvent) => {
  if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return
  e.preventDefault()
  e.stopPropagation()
  move(e.key === 'ArrowLeft' ? -1 : 1)
}

/** 그림 하나를 창 크기로 본다. `at` 이 null 이면 닫혀 있다 */
export function Lightbox({ items, label, at, onAt }: { items: Shot[]; label: string; at: number | null; onAt: (at: number | null) => void }) {
  const t = useT()
  const now = at === null ? undefined : items[at]
  const many = items.length > 1
  const move = (by: number) => onAt(((at ?? 0) + by + items.length) % items.length)
  return (
    <Dialog open={!!now} onOpenChange={(o) => o || onAt(null)}>
      {now ? (
        <DialogContent title={now.title ?? label} description={now.body} closeLabel={t('common.close')} className="max-w-picture" onKeyDown={many ? arrowKeys(move) : undefined}>
          <div className="group/shot relative">
            <div className="flex max-h-picture-tall justify-center overflow-hidden rounded-lg border border-line bg-muted">
              <StorePicture of={now.picture} alt={now.title} className="h-auto max-h-picture-tall w-auto max-w-full object-contain" />
            </div>
            {many ? <Arrows move={move} /> : null}
          </div>
        </DialogContent>
      ) : null}
    </Dialog>
  )
}

/** 큰 그림 하나와 고르는 줄. 그림을 누르면 창 크기로 커진다. 세로로 긴 그림(`tall`)은 한 줄에 나란히 놓는다 */
export function Gallery({ items, label, ratio = 'aspect-[16/10]', tall }: { items: Shot[]; label: string; ratio?: string; tall?: boolean }) {
  const t = useT()
  const [at, setAt] = React.useState(0)
  const [large, setLarge] = React.useState(false)
  const now = items[Math.min(at, items.length - 1)]
  if (!now) return null
  const many = items.length > 1
  const move = (by: number) => setAt((i) => (i + by + items.length) % items.length)
  const enlarge = (i: number) => {
    setAt(i)
    setLarge(true)
  }
  return (
    <div role="group" aria-label={label} onKeyDown={many ? arrowKeys(move) : undefined} className="flex min-w-0 flex-col gap-3">
      {tall ? (
        <div className="grid grid-cols-3 gap-3">
          {items.map((it, i) => (
            <button key={i} type="button" aria-label={t('store.zoom')} onClick={() => enlarge(i)} className="block aspect-[2/3] cursor-zoom-in overflow-hidden rounded-xl border border-line bg-muted">
              <StorePicture of={it.picture} />
            </button>
          ))}
        </div>
      ) : (
        <div className="group/shot relative">
          <button type="button" aria-label={t('store.zoom')} onClick={() => enlarge(at)} className={cn('block w-full cursor-zoom-in overflow-hidden rounded-xl border border-line bg-muted', ratio)}>
            <StorePicture of={now.picture} alt={now.title} />
          </button>
          {many ? <Arrows move={move} /> : null}
        </div>
      )}
      {now.title && !tall ? (
        <p className="text-sub text-ink2">
          <b className="font-semibold text-ink">{now.title}</b>
          {now.body ? <span className="ml-2">{now.body}</span> : null}
        </p>
      ) : null}
      {many && !tall ? (
        <div className="grid auto-cols-fr grid-flow-col gap-2">
          {items.map((it, i) => (
            <button
              key={i}
              type="button"
              aria-current={i === at}
              aria-label={it.title ?? String(i + 1)}
              onClick={() => setAt(i)}
              className={cn('block overflow-hidden rounded-md border bg-muted transition-colors', ratio, i === at ? 'border-ink ring-1 ring-ink' : 'border-line hover:border-ring')}
            >
              <StorePicture of={it.picture} />
            </button>
          ))}
        </div>
      ) : null}
      <Lightbox items={items} label={label} at={large ? at : null} onAt={(i) => (i === null ? setLarge(false) : setAt(i))} />
    </div>
  )
}

/** 사용 방법: 순서대로 왼쪽 글, 오른쪽 그 화면 */
export function HowSteps({ items }: { items: PictureCard[] }) {
  return (
    <ol className="flex flex-col gap-6">
      {items.map((s, i) => (
        <li key={s.title} className="grid grid-cols-1 items-center gap-4 md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] md:gap-8">
          <div className="flex gap-3">
            <span className="mt-px inline-flex size-6 shrink-0 items-center justify-center rounded-full bg-ink text-meta font-semibold text-bg tabular-nums">{i + 1}</span>
            <div>
              <h4 className="text-heading font-semibold text-ink">{s.title}</h4>
              <p className="mt-1 text-body text-ink2">{s.body}</p>
            </div>
          </div>
          <Frame>
            <StorePicture of={s.picture} />
          </Frame>
        </li>
      ))}
    </ol>
  )
}

function FlowNode({ n }: { n: AboutStep }) {
  const t = useT()
  return (
    <div className="rounded-lg border border-line bg-panel px-3 py-2.5">
      <div className="flex items-center gap-1.5 text-sub font-medium text-ink">
        <span className="min-w-0">{n.title}</span>
        {n.ai ? <Badge tone="accent">{t('store.uses_ai')}</Badge> : null}
      </div>
      {n.body ? <p className="mt-0.5 text-meta text-ink2">{n.body}</p> : null}
    </div>
  )
}

function FlowSide({ label, items }: { label: string; items: AboutStep[] }) {
  return (
    <div className="flex min-w-0 flex-col justify-center gap-2">
      <div className="text-meta font-medium text-ink2">{label}</div>
      {items.map((n) => (
        <FlowNode key={n.title} n={n} />
      ))}
    </div>
  )
}

const FLOW_ARROW = (
  <div aria-hidden className="flex items-center justify-center text-ink2 max-@2xl:rotate-90 [&_svg]:size-5">
    <ArrowRight />
  </div>
)

/** 작동 흐름: 넣는 것 → 하는 일(위에서 아래로) → 받는 것. 넣는 것과 받는 것은 없을 수 있다 */
export function Flow({ from, work, to = [], gives, where }: { from: AboutStep[]; work: AboutStep[]; to?: AboutStep[]; gives: string; where: string }) {
  const t = useT()
  const cols = from.length && to.length ? '@2xl:grid-cols-[minmax(0,4fr)_auto_minmax(0,5fr)_auto_minmax(0,4fr)]' : from.length ? '@2xl:grid-cols-[minmax(0,4fr)_auto_minmax(0,6fr)]' : ''
  return (
    <div className="@container">
      <div className={cn('grid grid-cols-1 items-stretch gap-3', cols)}>
        {from.length ? (
          <>
            <FlowSide label={gives} items={from} />
            {FLOW_ARROW}
          </>
        ) : null}
        <div className="flex min-w-0 flex-col justify-center rounded-xl border border-dashed border-input p-4">
          <div className="mb-3 text-meta font-medium text-ink2">{where}</div>
          {work.map((n, i) => (
            <React.Fragment key={i}>
              {i ? (
                <div aria-hidden className="flex justify-center py-1 text-ink2 [&_svg]:size-4">
                  <ArrowDown />
                </div>
              ) : null}
              <FlowNode n={n} />
            </React.Fragment>
          ))}
        </div>
        {to.length ? (
          <>
            {FLOW_ARROW}
            <FlowSide label={t('store.flow_out')} items={to} />
          </>
        ) : null}
      </div>
    </div>
  )
}
