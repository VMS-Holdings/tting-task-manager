// 메일 HTML 을 화면에 넣기 전에 거른다: 스크립트 · 입력 양식은 빼고, 바깥 그림은 사용자가 볼 때까지 받지 않는다.
import DOMPurify from 'dompurify'

export interface Cleaned {
  /** 문서에 넣지 않은 `<body>`. 메일의 `body {}` 스타일이 그대로 걸리게 실제 body 요소를 쓴다 */
  body: HTMLElement
  css: string
  /** 색을 정한 메일. 흰 종이 위에 그린다 */
  styled: boolean
  /** 받지 않은 바깥 그림 주소 */
  remote: string[]
}

const FORBID_TAGS = ['form', 'input', 'button', 'textarea', 'select', 'option', 'optgroup', 'datalist', 'output', 'meter', 'progress', 'dialog', 'audio', 'video', 'source', 'track', 'map', 'area']
const FORBID_ATTR = ['srcset', 'sizes', 'ping', 'autofocus', 'contenteditable', 'tabindex', 'popover', 'popovertarget', 'slot', 'part', 'usemap', 'loading', 'accesskey', 'draggable', 'inert']
const BODY_ATTR = ['bgcolor', 'background', 'text', 'link', 'class', 'dir', 'lang', 'style']
const REMOTE = /^https?:\/\//i
const LINK = /^(?:https?:\/\/|mailto:|tel:)/i
/** 열었는지 알려고 넣은 보이지 않는 그림 */
const PIXEL_MAX = 2

const CSS_ESCAPE = /\\([0-9a-f]{1,6})\s?/gi
const CSS_URL = /url\(\s*(?:"([^"]*)"|'([^']*)'|([^)"'\s]*))\s*\)/gi
const COLORED = /(?:^|[;{\s"])(?:color|background(?:-color|-image)?)\s*:/i

const absolute = (url: string): string => (url.trim().startsWith('//') ? `https:${url.trim()}` : url.trim())

/** 바깥 주소를 부르는 자리를 `image` 가 준 것으로 바꾼다. 주지 않으면 비운다 */
export function cleanCss(css: string, image: (url: string) => string | undefined = () => undefined): string {
  return css
    .replace(CSS_ESCAPE, (all, hex: string) => {
      const c = String.fromCodePoint(Math.min(parseInt(hex, 16), 0x10ffff))
      return /[\w@(:/-]/.test(c) ? c : all
    })
    .replace(/<!--|-->/g, '')
    .replace(/@(?:import|charset|namespace)[^;]*;?/gi, '')
    .replace(/@font-face\s*\{[^}]*\}/gi, '')
    .replace(/image-set\(/gi, 'no-image-set(')
    // 흰 종이 위에 그리므로 어두운 화면용 색은 쓰지 않는다
    .replace(/\(\s*prefers-color-scheme\s*:\s*dark\s*\)/gi, '(max-width:0)')
    .replace(CSS_URL, (_all, a?: string, b?: string, c?: string) => {
      const url = absolute(a ?? b ?? c ?? '')
      if (/^data:image\/[\w.+-]+[;,]/i.test(url)) return `url("${url.replaceAll('"', '%22')}")`
      const got = REMOTE.test(url) ? image(url) : undefined
      return got ? `url("${got}")` : 'none'
    })
}

const urlsIn = (css: string): string[] => {
  const out: string[] = []
  cleanCss(css, (u) => void out.push(u) as undefined)
  return out
}

function isPixel(img: Element): boolean {
  const size = (k: string) => {
    const v = img.getAttribute(k) ?? new RegExp(`(?:^|;)\\s*${k}\\s*:\\s*([\\d.]+)`, 'i').exec(img.getAttribute('style') ?? '')?.[1]
    return v ? parseFloat(v) : Infinity
  }
  return size('width') <= PIXEL_MAX || size('height') <= PIXEL_MAX || /display\s*:\s*none/i.test(img.getAttribute('style') ?? '')
}

/** 받지 않은 그림의 주소를 두는 자리. 보기를 누르면 `showImages` 가 채운다 */
const HELD = { src: 'data-remote-src', background: 'data-remote-background', style: 'data-remote-style' } as const

function hold(el: Element, remote: Set<string>): void {
  if (el.tagName === 'IMG') {
    const src = absolute(el.getAttribute('src') ?? '')
    if (!/^data:image\//i.test(src)) el.removeAttribute('src')
    if (REMOTE.test(src)) {
      if (isPixel(el)) return el.remove()
      el.setAttribute(HELD.src, src)
      remote.add(src)
    }
  }
  const bg = absolute(el.getAttribute('background') ?? '')
  if (bg) {
    el.removeAttribute('background')
    if (REMOTE.test(bg)) {
      el.setAttribute(HELD.background, bg)
      remote.add(bg)
    }
  }
  const style = el.getAttribute('style')
  if (!style) return
  const urls = urlsIn(style)
  if (urls.length) {
    el.setAttribute(HELD.style, style)
    urls.forEach((u) => remote.add(u))
  }
  el.setAttribute('style', cleanCss(style))
}

const elements = (body: HTMLElement): Element[] => [body, ...body.querySelectorAll('*')]

export function clean(html: string): Cleaned {
  const doc = new DOMParser().parseFromString(html, 'text/html')
  const css = [...doc.querySelectorAll('style')]
    .map((s) => {
      s.remove()
      const media = s.getAttribute('media')
      return media ? `@media ${media.replace(/[{}]/g, '')} {${s.textContent}}` : s.textContent
    })
    .join('\n')
  // 화면의 문서에 들어온 그림은 붙이지 않아도 바로 받기 시작한다. 주소를 다 뺄 때까지 따로 둔 문서에서 다룬다
  const { body } = document.implementation.createHTMLDocument('')
  for (const k of BODY_ATTR) {
    const v = doc.body.getAttribute(k)
    if (v) body.setAttribute(k, v)
  }
  body.innerHTML = DOMPurify.sanitize(doc.body.innerHTML.replace(/(\ssrc\s*=\s*["'])\/\//gi, '$1https://'), {
    USE_PROFILES: { html: true },
    FORBID_TAGS: [...FORBID_TAGS, 'style'],
    FORBID_ATTR,
    ALLOW_DATA_ATTR: false,
    // 주소가 아닌 값(width="300")도 이 규칙을 지난다
    ALLOWED_URI_REGEXP: /^(?:(?:https?|mailto|tel):|[^a-z]|[a-z+.-]+(?:[^a-z+.:-]|$))/i,
  })
  const all = elements(body)
  const styled = COLORED.test(css) || all.some((e) => COLORED.test(` ${e.getAttribute('style') ?? ''}`) || e.hasAttribute('bgcolor') || e.hasAttribute('background') || e.hasAttribute('color') || (e === body && e.hasAttribute('text')))
  const remote = new Set(urlsIn(css))
  all.forEach((e) => hold(e, remote))
  // 링크의 실제 주소를 보인다. 글과 다른 곳으로 데려가는 메일이 있다
  for (const a of body.querySelectorAll('a[href]')) {
    const to = a.getAttribute('href')!.trim()
    if (LINK.test(to)) a.setAttribute('title', to)
    else a.removeAttribute('href')
  }
  return { body: document.adoptNode(body), css, styled, remote: [...remote] }
}

/** 받은 그림(`주소 → data:`)을 제자리에 넣는다 */
export function showImages(body: HTMLElement, images: Record<string, string>): void {
  const get = (u: string) => images[u]
  for (const e of elements(body)) {
    const src = e.getAttribute(HELD.src)
    if (src && images[src]) e.setAttribute('src', images[src])
    const style = e.getAttribute(HELD.style)
    if (style) e.setAttribute('style', cleanCss(style, get))
    const bg = images[e.getAttribute(HELD.background) ?? '']
    if (bg) (e as HTMLElement).style.backgroundImage = `url("${bg}")`
  }
}

const QUOTES = '.gmail_quote, .gmail_quote_container, blockquote[type="cite"], .yahoo_quoted, .moz-cite-prefix, #appendonsend, #divRplyFwdMsg, #x_divRplyFwdMsg, #mail-editor-reference-message-container'
const FORWARDED = /^\s*-{3,}\s*Forwarded message/i
const hasText = (n: Node | null): boolean => !!n?.textContent?.trim() || (n instanceof Element && !!n.querySelector('img'))

/** 인용한 지난 메일의 요소들. 그 앞에 쓴 글이 없으면 없는 것으로 본다 */
export function quoteIn(body: HTMLElement): HTMLElement[] {
  const first = [...body.querySelectorAll<HTMLElement>(QUOTES)].find((e) => !e.parentElement?.closest(QUOTES))
  if (!first || FORWARDED.test(first.textContent ?? '')) return []
  const before = document.createRange()
  before.setStart(body, 0)
  before.setEndBefore(first)
  if (!hasText(before.cloneContents())) return []
  // 머리 줄만 표시하는 메일 앱(Outlook · Thunderbird)은 그 뒤가 모두 인용이다
  const marker = first.matches('.moz-cite-prefix, #appendonsend, #divRplyFwdMsg, #x_divRplyFwdMsg')
  const after = marker ? siblingsAfter(first).filter((e) => e instanceof HTMLElement) : []
  if (!marker && siblingsAfter(first).some(hasText)) return []
  return [first, ...after]
}

function siblingsAfter(e: Element): ChildNode[] {
  const out: ChildNode[] = []
  for (let n = e.nextSibling; n; n = n.nextSibling) out.push(n)
  return out
}
