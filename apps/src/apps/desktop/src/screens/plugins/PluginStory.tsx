// 플러그인의 상품 설명: 그림이 틈 없이 이어지는 세로 판. 표지 → 좋은 점과 화면 → 사용 방법 → 작동 흐름
import { cn } from '@tting-task-manager/ui'
import * as React from 'react'
import type { AboutCard, PluginAbout } from '../../api-types'
import { useT } from '../../i18n'
import { Flow, Lightbox, PictureTheme, type Shot, StorePicture } from '../../parts/store'
import type { Entry } from './model'
import { categoryName } from './PluginShelf'
import { tileFor } from './tile'

type Zoom = (image: string) => void
type Tone = 'tile' | 'night' | 'plain'

/** 소개의 그림을 창 크기로 보기. 누른 그림에서 열리고 앞뒤로 넘긴다 */
export function useZoom(entry: Entry, items: AboutCard[], label: string): [Zoom, React.ReactNode] {
  const [at, setAt] = React.useState<number | null>(null)
  const shots: Shot[] = items.map(({ image, title, body }) => ({ picture: { plugin: entry.id, name: image }, title, body }))
  const zoom: Zoom = (image) => setAt(items.findIndex((i) => i.image === image))
  return [zoom, <Lightbox key="zoom" items={shots} label={label} at={at} onAt={setAt} />]
}

export function ShotButton({ entry, card, zoom, className, children }: { entry: Entry; card: AboutCard; zoom: Zoom; className?: string; children?: React.ReactNode }) {
  const t = useT()
  return (
    <button type="button" aria-label={`${t('store.zoom')}: ${card.title}`} onClick={() => zoom(card.image)} className={cn('relative block w-full cursor-zoom-in overflow-hidden border border-line bg-muted', className)}>
      <StorePicture of={{ plugin: entry.id, name: card.image }} className="object-left-top" />
      {children}
    </button>
  )
}

function Panel({ entry, tone, className, children }: { entry: Entry; tone: Tone; className?: string; children: React.ReactNode }) {
  return (
    <PictureTheme.Provider value={tone === 'night' ? 'dark' : null}>
      <div data-theme={tone === 'night' ? 'dark' : undefined} className={cn('text-ink', tone === 'plain' ? 'bg-panel' : 'bg-bg')}>
        <div className={cn('flex flex-col', tone === 'tile' && tileFor(entry).ground, className)}>{children}</div>
      </div>
    </PictureTheme.Provider>
  )
}

const TONES: Tone[] = ['night', 'tile', 'plain']
const toneAt = (i: number): Tone => TONES[i % TONES.length]!

/** 좋은 점이나 화면 하나. 바탕과 배치를 번갈아 놓는다: 글 아래 큰 그림 · 오른쪽으로 잘린 그림 · 왼쪽으로 잘린 그림 */
function Point({ entry, card, i, zoom }: { entry: Entry; card: AboutCard; i: number; zoom: Zoom }) {
  const t = useT()
  const side = i % TONES.length
  const words = (
    <>
      <span className="text-sub font-semibold text-ink2 tabular-nums">{t('plugins.point', { n: String(i + 1).padStart(2, '0') })}</span>
      <h4 className="mt-2 text-headline font-bold text-balance text-ink">{card.title}</h4>
      {card.body ? <p className="mt-3 text-heading text-pretty text-ink2">{card.body}</p> : null}
    </>
  )
  if (!side)
    return (
      <Panel entry={entry} tone={toneAt(i)} className="px-8 pt-14 @xl:px-12">
        <div className="mx-auto max-w-[34rem] text-center">{words}</div>
        <ShotButton entry={entry} card={card} zoom={zoom} className="mt-9 aspect-[16/9] rounded-t-xl border-b-0" />
      </Panel>
    )
  const right = side === 1
  return (
    <Panel entry={entry} tone={toneAt(i)} className="py-14">
      <div className={cn('grid grid-cols-1 items-center gap-8 @xl:gap-10', right ? '@xl:grid-cols-[minmax(0,4fr)_minmax(0,6fr)]' : '@xl:grid-cols-[minmax(0,6fr)_minmax(0,4fr)]')}>
        <div className={cn('px-8', right ? '@xl:pr-0 @xl:pl-12' : '@xl:order-last @xl:pr-12 @xl:pl-0')}>{words}</div>
        <div className={right ? 'pl-8 @xl:pl-0' : 'pr-8 @xl:pr-0'}>
          <ShotButton entry={entry} card={card} zoom={zoom} className={cn('aspect-[4/3]', right ? 'rounded-l-xl border-r-0' : 'rounded-r-xl border-l-0')} />
        </div>
      </div>
    </Panel>
  )
}

function PartTitle({ children }: { children: React.ReactNode }) {
  return <h3 className="text-center text-headline font-bold text-balance text-ink">{children}</h3>
}

/** `steps` 를 끄면 사용 방법을 뺀다: 설치한 뒤에는 온보딩에 있다. `part` 는 따라다니는 줄이 찾는 자리 */
export function PluginStory({ entry, about: a, zoom, steps = true }: { entry: Entry; about: PluginAbout; zoom: Zoom; steps?: boolean }) {
  const t = useT()
  const points = [...a.good, ...a.screens]
  const title = entry.catalog?.headline ?? a.short?.title
  const how: Tone = toneAt(points.length - 1) === 'tile' ? 'plain' : 'tile'
  return (
    <div className="@container mx-auto w-full max-w-page-read overflow-hidden rounded-xl border border-line" data-testid="plugin-story">
      <section data-part="story" aria-label={t('plugins.nav_story')}>
        <Panel entry={entry} tone="tile" className="px-8 pt-16 @xl:px-12">
          <div className="mx-auto max-w-[40rem] text-center">
            <p className="text-heading font-semibold text-ink2">{title ? entry.name : categoryName(entry)}</p>
            <h3 className="mt-3 text-headline font-bold text-balance text-ink @xl:text-display">{title ?? entry.name}</h3>
            <p className="mt-4 text-heading text-pretty text-ink2">{entry.description}</p>
          </div>
          <div className="mt-10 aspect-[16/9] overflow-hidden rounded-t-xl border border-b-0 border-line bg-muted">
            <StorePicture of={{ plugin: entry.id, name: 'cover' }} className="object-left-top" />
          </div>
        </Panel>
        {points.map((c, i) => (
          <Point key={c.image} entry={entry} card={c} i={i} zoom={zoom} />
        ))}
      </section>
      {steps && a.steps.length ? (
        <section data-part="steps" aria-label={t('plugins.sect_steps')}>
          <Panel entry={entry} tone={how} className="gap-10 px-8 py-16 @xl:px-12">
            <PartTitle>{t('plugins.sect_steps')}</PartTitle>
            <ol className="flex flex-col gap-12">
              {a.steps.map((s, i) => (
                <li key={s.image} className="flex flex-col gap-5">
                  <div className="flex gap-3.5">
                    <span className={cn('flex size-9 shrink-0 items-center justify-center rounded-full text-heading font-bold text-paper tabular-nums', tileFor(entry).solid)}>{i + 1}</span>
                    <div className="min-w-0 pt-1">
                      <h4 className="text-title font-semibold text-ink">{s.title}</h4>
                      {s.body ? <p className="mt-1 text-body text-ink2">{s.body}</p> : null}
                    </div>
                  </div>
                  <ShotButton entry={entry} card={s} zoom={zoom} className="aspect-[16/10] rounded-xl" />
                </li>
              ))}
            </ol>
          </Panel>
        </section>
      ) : null}
      {a.flow ? (
        <section data-part="flow" aria-label={t('plugins.sect_flow')}>
          <Panel entry={entry} tone="night" className="gap-9 px-6 py-16 @xl:px-10">
            <PartTitle>{t('plugins.sect_flow')}</PartTitle>
            <Flow {...a.flow} gives={t('plugins.flow_in')} where={t('plugins.flow_here')} />
          </Panel>
        </section>
      ) : null}
    </div>
  )
}
