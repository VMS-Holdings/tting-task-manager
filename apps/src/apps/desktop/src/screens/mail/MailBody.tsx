// 메일 본문. HTML 은 거른 뒤 Shadow DOM 에 넣어 앱의 스타일과 섞이지 않게 하고, 바깥 그림은 볼 때까지 받지 않는다.
import { Button, cn, Skeleton } from '@tting-task-manager/ui'
import { Ellipsis, ImageOff } from 'lucide-react'
import * as React from 'react'
import { call, openUrl } from '../../api'
import type { MailMessage, MailOpened } from '../../api-types'
import { useT } from '../../i18n'
import { clean, cleanCss, quoteIn, showImages } from './clean'
import { splitLinks, splitQuote } from './model'

/** 메일이 정하지 않은 것만 채운다. 메일의 스타일이 뒤에 와서 이긴다. 받지 않은 그림은 메일이 적은 높이를 지킨다(auto 면 WebKit 이 글자 비율로 키운다) */
const BASE = `
:host { display: block; user-select: text; -webkit-user-select: text; overflow-wrap: anywhere }
body { margin: 0 }
img { max-width: 100% }
img[src] { height: auto }
a { color: var(--down) }
blockquote { margin: 0 0 0 4px; padding-left: 12px; border-left: 2px solid var(--line) }
pre { white-space: pre-wrap }
[hidden] { display: none !important }
`
/** 칸보다 넓은 메일은 여기까지 줄이고, 더 넓으면 옆으로 넘긴다 */
const ZOOM_MIN = 0.55
/** 한 번에 받는 그림 수 */
const IMAGES_MAX = 60

function follow(href: string, onMailto: (address: string) => void): void {
  if (!/^mailto:/i.test(href)) return void openUrl(href)
  const to = href.slice(7).split('?')[0]!
  try {
    onMailto(decodeURIComponent(to))
  } catch {
    onMailto(to)
  }
}

export interface BodyProps {
  mail: MailMessage
  opened?: MailOpened
  /** 원문을 받지 못했다 */
  failed: boolean
  autoImages: boolean
  /** 앞으로 그림을 늘 부른다. 스팸이면 없다 */
  onAutoImages?: () => void
  onMailto: (address: string) => void
}

export function MailBody({ mail: m, opened, failed, ...p }: BodyProps) {
  const t = useT()
  // 자동으로 보낸 메일은 대개 HTML 이라 모아 둔 글을 먼저 보이면 화면이 크게 바뀐다
  if (!opened && !failed && !m.sent && m.automated)
    return (
      <div aria-busy className="flex flex-col gap-2 py-1">
        <Skeleton className="h-4 w-3/4" />
        <Skeleton className="h-4 w-1/2" />
        <Skeleton className="h-4 w-2/3" />
      </div>
    )
  return (
    <>
      {opened?.html ? <HtmlBody html={opened.html} {...p} /> : <TextBody text={opened?.text || m.body || ''} onMailto={p.onMailto} />}
      {failed && !m.sent && (m.automated || m.files.length) ? <p className="mt-3 text-meta text-ink2">{t('mail.partial')}</p> : null}
    </>
  )
}

/** 인용한 지난 메일을 펴는 단추 */
function QuotePill({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  const t = useT()
  return (
    <button
      type="button"
      aria-expanded={open}
      aria-label={open ? t('mail.hide_quote') : t('mail.show_quote')}
      onClick={onToggle}
      className="tap-target mt-3 flex h-3.5 w-fit cursor-default items-center rounded-full bg-muted px-2 text-ink2 hover:text-ink"
    >
      <Ellipsis className="size-4" />
    </button>
  )
}

function HtmlBody({ html, autoImages, onAutoImages, onMailto }: Omit<BodyProps, 'mail' | 'opened' | 'failed'> & { html: string }) {
  const t = useT()
  const host = React.useRef<HTMLDivElement>(null)
  const mail = React.useMemo(() => {
    const c = clean(html)
    return { ...c, quote: quoteIn(c.body) }
  }, [html])
  const [quoted, setQuoted] = React.useState(false)
  const [wanted, setWanted] = React.useState(false)
  const [images, setImages] = React.useState<Record<string, string>>()
  const mailto = React.useRef(onMailto)
  React.useLayoutEffect(() => {
    mailto.current = onMailto
  })

  React.useLayoutEffect(() => {
    const el = host.current!
    const root = el.shadowRoot ?? el.attachShadow({ mode: 'open' })
    const style = document.createElement('style')
    style.textContent = `${BASE}\n${cleanCss(mail.css, (u) => images?.[u])}`
    if (images) showImages(mail.body, images)
    root.replaceChildren(style, mail.body)
    const click = (e: Event) => {
      const a = e.target instanceof Element ? e.target.closest('a[href]') : null
      if (!a) return
      e.preventDefault()
      if (e.type === 'click') follow(a.getAttribute('href')!, mailto.current)
    }
    const fit = () => {
      mail.body.style.removeProperty('zoom')
      const [have, need] = [el.clientWidth, mail.body.scrollWidth]
      if (have && need > have + 1) mail.body.style.setProperty('zoom', String(Math.max(ZOOM_MIN, have / need)))
    }
    fit()
    const ro = new ResizeObserver(fit)
    ro.observe(el)
    root.addEventListener('click', click)
    root.addEventListener('auxclick', click)
    // 그림을 받아 넓어진 메일
    root.addEventListener('load', fit, true)
    return () => {
      ro.disconnect()
      root.removeEventListener('click', click)
      root.removeEventListener('auxclick', click)
      root.removeEventListener('load', fit, true)
    }
  }, [mail, images])

  React.useLayoutEffect(() => {
    for (const e of mail.quote) e.hidden = !quoted
  }, [mail, quoted])

  const load = (autoImages || wanted) && !images && mail.remote.length > 0
  React.useEffect(() => {
    if (!load) return
    let live = true
    const parts = Array.from({ length: Math.ceil(mail.remote.length / IMAGES_MAX) }, (_, i) => mail.remote.slice(i * IMAGES_MAX, (i + 1) * IMAGES_MAX))
    void Promise.all(parts.map((urls) => call('mail.images', { urls }).then((r) => r.items, () => ({})))).then((got) => live && setImages(Object.assign({}, ...got) as Record<string, string>))
    return () => {
      live = false
    }
  }, [load, mail])

  return (
    <>
      {mail.remote.length && !autoImages && !wanted ? (
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1 rounded-md bg-tertiary py-1 pr-1 pl-3 text-meta text-ink2">
          <ImageOff className="size-4 shrink-0" />
          <span className="min-w-0 flex-1 basis-48">{t('mail.images_blocked')}</span>
          <Button size="sm" variant="ghost" onClick={() => setWanted(true)}>
            {t('mail.show_images')}
          </Button>
          {onAutoImages ? (
            <Button size="sm" variant="ghost" onClick={onAutoImages}>
              {t('mail.always_images')}
            </Button>
          ) : null}
        </div>
      ) : null}
      {/* 메일이 정한 스타일이 이 상자 밖에 그리지 못하게 가둔다 */}
      <div data-theme={mail.styled ? 'light' : undefined} data-testid="mail-html" className={cn('overflow-x-auto text-body text-ink [contain:content]', mail.styled && 'rounded-md bg-paper')}>
        <div ref={host} />
      </div>
      {mail.quote.length ? <QuotePill open={quoted} onToggle={() => setQuoted(!quoted)} /> : null}
    </>
  )
}

function Linked({ text, onMailto }: { text: string; onMailto: (address: string) => void }) {
  return splitLinks(text).map((s, i) =>
    i % 2 ? (
      <a
        key={i}
        href={s}
        className="text-down hover:underline"
        onClick={(e) => {
          e.preventDefault()
          follow(s, onMailto)
        }}
      >
        {s}
      </a>
    ) : (
      s
    ),
  )
}

export function TextBody({ text, onMailto }: { text: string; onMailto: (address: string) => void }) {
  const [body, quote] = React.useMemo(() => splitQuote(text), [text])
  const [open, setOpen] = React.useState(false)
  return (
    <div className="text-body break-words whitespace-pre-wrap text-ink select-text">
      <Linked text={body} onMailto={onMailto} />
      {quote ? <QuotePill open={open} onToggle={() => setOpen(!open)} /> : null}
      {quote && open ? (
        <div className="mt-3 border-l-2 border-line pl-3 text-ink2">
          <Linked text={quote.replace(/^> ?/gm, '')} onMailto={onMailto} />
        </div>
      ) : null}
    </div>
  )
}
