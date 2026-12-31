// 플러그인의 숏폼: 영상의 첫 장면과 같은 모양의 표지, 그 위에서 도는 영상, 목록에서 하나씩만 돌게 하는 차례
import { cn } from '@tting-task-manager/ui'
import { Play } from 'lucide-react'
import * as React from 'react'
import type { PluginAbout } from '../../api-types'
import { useInView } from '../../parts/in-view'
import { PictureTheme, ShortVideo, StorePicture, useShortUrl } from '../../parts/store'
import { iconOf } from './icons'
import type { Entry } from './model'
import { tileFor } from './tile'

/** 영상 첫 장면의 큰 문구. 목록에 없으면 영상을 찍는 쪽과 같은 차례로 소개에서 고른다. 소개를 받는 동안은 비워 둔다 */
const headline = (e: Entry, a: PluginAbout | null | undefined): string =>
  e.catalog?.headline ?? (a === undefined ? '' : (a?.short?.title ?? a?.good[0]?.title ?? a?.screens[0]?.title ?? e.description))

const LINE_SIZES = ['text-[9.4cqw]', 'text-[8.4cqw]', 'text-[7.4cqw]', 'text-[6.5cqw]']

/** 큰 문구. 영상과 같이, 자리에 다 들어올 때까지 글자를 줄인다 */
function BigLine({ text }: { text: string }) {
  const ref = React.useRef<HTMLParagraphElement>(null)
  const [size, setSize] = React.useState(0)
  React.useLayoutEffect(() => {
    const el = ref.current
    if (!el || size === LINE_SIZES.length - 1) return
    const fit = () => el.scrollHeight > el.clientHeight + 1 && setSize(size + 1)
    fit()
    const watch = new ResizeObserver(fit)
    watch.observe(el)
    return () => watch.disconnect()
  }, [size])
  return (
    <p ref={ref} className={cn('absolute inset-x-[8.1cqw] top-[26.5cqw] h-[26cqw] overflow-hidden font-bold text-balance text-ink', LINE_SIZES[size], 'leading-[1.32]')}>
      {text}
    </p>
  )
}

/** 영상을 받기 전과 영상이 없는 플러그인의 자리. 크기는 영상(1080 × 1920)의 첫 장면을 칸의 폭에 맞춘 것이다 */
export function ShortPoster({ entry, about }: { entry: Entry; about: PluginAbout | null | undefined }) {
  const tile = tileFor(entry)
  const Icon = iconOf(about?.icon)
  const first = about?.screens[0]
  const line = headline(entry, about)
  return (
    <PictureTheme.Provider value="light">
      <div data-theme="light" data-poster className="size-full bg-paper">
        <div className={cn('@container relative size-full overflow-hidden', tile.ground)}>
          <div className="absolute inset-x-[8.1cqw] top-[12.2cqw] flex items-center gap-[2.4cqw]">
            <span aria-hidden className={cn('flex size-[7.8cqw] shrink-0 items-center justify-center rounded-[1.9cqw] text-paper [&_svg]:size-[4.4cqw]', tile.solid)}>
              <Icon />
            </span>
            <span className="truncate text-[4.1cqw] font-semibold text-ink">{entry.name}</span>
          </div>
          <BigLine key={line} text={line} />
          <div className="absolute inset-x-[5.2cqw] top-[54.4cqw] bottom-[12.2cqw] flex items-center justify-center overflow-hidden rounded-[4.4cqw] border border-line bg-panel text-ink2 [&_svg]:size-[16cqw]">
            {first ? <StorePicture of={{ plugin: entry.id, name: first.image }} className="object-left-top" /> : <Icon strokeWidth={1.25} />}
          </div>
        </div>
      </div>
    </PictureTheme.Provider>
  )
}

interface ReelTurn {
  on: string | null
  see: (key: string, seen: boolean) => void
  point: (key: string | null) => void
}
const ReelContext = React.createContext<ReelTurn>({ on: null, see: () => {}, point: () => {} })

/** 한 번에 영상 하나만 돈다: 가리킨 칸이 먼저고, 없으면 보이는 칸 가운데 `order` 의 맨 앞. `auto` 가 아니면 가리킨 칸만 돈다 */
export function Reel({ order, active, auto = true, children }: { order: string[]; active: boolean; auto?: boolean; children: React.ReactNode }) {
  const [seen, setSeen] = React.useState<ReadonlySet<string>>(new Set())
  const [at, point] = React.useState<string | null>(null)
  const [still] = React.useState(() => window.matchMedia('(prefers-reduced-motion: reduce)').matches)
  const see = React.useCallback((key: string, on: boolean) => {
    setSeen((was) => {
      if (was.has(key) === on) return was
      const next = new Set(was)
      if (on) next.add(key)
      else next.delete(key)
      return next
    })
  }, [])
  const first = auto && !still ? (order.find((k) => seen.has(k)) ?? null) : null
  const on = active ? (at ?? first) : null
  const turn = React.useMemo(() => ({ on, see, point }), [on, see])
  return <ReelContext.Provider value={turn}>{children}</ReelContext.Provider>
}

export const useReel = () => React.useContext(ReelContext)

/** 목록 칸의 숏폼. 칸이 가까이 왔을 때만 받고, 차례가 아니면 첫 장면으로 돌아가 있다 */
export function CardShort({ entry, about, near }: { entry: Entry; about: PluginAbout | null | undefined; near: boolean }) {
  const reel = useReel()
  const box = React.useRef<HTMLDivElement>(null)
  const video = React.useRef<HTMLVideoElement>(null)
  const seen = useInView(box, { threshold: 0.6 })
  const has = !!entry.catalog?.short
  const url = useShortUrl(near && has ? entry.id : null)
  const [ready, setReady] = React.useState<string | null>(null)
  const { see } = reel
  const { key } = entry
  React.useEffect(() => {
    see(key, seen && has)
    return () => see(key, false)
  }, [see, key, seen, has])
  const shown = !!url && ready === url
  const mine = reel.on === key
  React.useEffect(() => {
    const v = video.current
    if (!v || !shown) return
    if (mine) return void v.play().catch(() => {})
    v.pause()
    v.currentTime = 0
  }, [mine, shown])
  return (
    <div ref={box} className="relative size-full">
      <ShortPoster entry={entry} about={about} />
      {url ? (
        <video
          ref={video}
          src={url}
          muted
          loop
          playsInline
          preload="auto"
          tabIndex={-1}
          aria-hidden
          onLoadedData={() => setReady(url)}
          className={cn('absolute inset-0 size-full object-cover', shown ? 'opacity-100' : 'opacity-0')}
        />
      ) : null}
      {has && !mine ? (
        <span aria-hidden className="absolute right-3 bottom-3 flex size-8 items-center justify-center rounded-full border border-line bg-panel text-ink shadow-card [&_svg]:size-3.5">
          <Play />
        </span>
      ) : null}
    </div>
  )
}

/** 상세 맨 위의 숏폼. 영상이 없으면 표지가 그대로 남는다 */
export function BigShort({ entry, about }: { entry: Entry; about: PluginAbout | null | undefined }) {
  const url = useShortUrl(entry.catalog?.short ? entry.id : null)
  const [broken, setBroken] = React.useState<string | null>(null)
  return url && broken !== url ? <ShortVideo url={url} onBroken={() => setBroken(url)} /> : <ShortPoster entry={entry} about={about} />
}
