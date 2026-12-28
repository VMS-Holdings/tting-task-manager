// Slack 글(mrkdwn): `*굵게*` · `<주소|제목>` · 맨 주소를 읽어 화면 조각 · 붙여넣기용 HTML · 일반 글로 바꾼다.

export interface SlackPiece {
  text: string
  url?: string
  bold?: boolean
}

const TOKEN = /<(https?:\/\/[^|>\s]+)(?:\|([^>\n]*))?>|(https?:\/\/[^\s<>]+)|\*([^*\n]+)\*/g
const BULLET = '• '

export function slackPieces(text: string): SlackPiece[] {
  const out: SlackPiece[] = []
  const re = new RegExp(TOKEN)
  let from = 0
  const plainUntil = (end: number) => {
    if (end > from) out.push({ text: text.slice(from, end) })
  }
  for (let m = re.exec(text); m; m = re.exec(text)) {
    const [, url, title, bare, bold] = m
    if (bold !== undefined) {
      const standsAlone = !/[^\s(]/.test(text[m.index - 1] ?? ' ') && !/[^\s.,:;!?)]/.test(text[re.lastIndex] ?? ' ')
      if (!standsAlone || bold !== bold.trim()) {
        re.lastIndex = m.index + 1
        continue
      }
      plainUntil(m.index)
      out.push(...slackPieces(bold).map((p) => ({ ...p, bold: true })))
    } else if (bare !== undefined) {
      const address = bare.replace(/[.,:;!?)]+$/, '')
      plainUntil(m.index)
      out.push({ text: address, url: address })
      re.lastIndex = m.index + address.length
    } else {
      plainUntil(m.index)
      out.push({ text: title?.trim() || url!, url })
    }
    from = re.lastIndex
  }
  plainUntil(text.length)
  return out
}

const escapeHtml = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

const lineHtml = (line: string) =>
  slackPieces(line)
    .map((p) => {
      const inner = p.url ? `<a href="${escapeHtml(p.url)}">${escapeHtml(p.text)}</a>` : escapeHtml(p.text)
      return p.bold ? `<b>${inner}</b>` : inner
    })
    .join('')

/** Slack 입력칸은 `text/html` 로 붙여넣은 링크 · 굵은 글 · 목록만 살린다 */
export function slackHtml(text: string): string {
  const out: string[] = []
  let items: string[] = []
  const closeList = () => {
    if (items.length) out.push(`<ul>${items.map((i) => `<li>${i}</li>`).join('')}</ul>`)
    items = []
  }
  for (const line of text.split('\n')) {
    if (line.startsWith(BULLET)) {
      items.push(lineHtml(line.slice(BULLET.length)))
      continue
    }
    closeList()
    out.push(`<p>${lineHtml(line) || '<br>'}</p>`)
  }
  closeList()
  return out.join('')
}

/** 링크를 못 살리는 곳에 붙일 글: `제목 주소` */
export function slackPlain(text: string): string {
  return text
    .split('\n')
    .map((line) =>
      slackPieces(line)
        .map((p) => {
          const words = p.bold ? `*${p.text}*` : p.text
          return p.url && p.url !== p.text ? `${words} ${p.url}` : words
        })
        .join(''),
    )
    .join('\n')
}
