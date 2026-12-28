import { describe, expect, it } from 'vitest'
import { slackHtml, slackPieces, slackPlain } from '../src/lib/slack-text'

const ISSUE = 'https://linear.app/acme/issue/ADS-412'

describe('slackPieces', () => {
  it('reads titled links, bare links and bold text', () => {
    expect(slackPieces(`*어제*: <${ISSUE}|광고 정산> 끝`)).toEqual([{ text: '어제', bold: true }, { text: ': ' }, { text: '광고 정산', url: ISSUE }, { text: ' 끝' }])
    expect(slackPieces(`Fix — done ${ISSUE}.`)).toEqual([{ text: 'Fix — done ' }, { text: ISSUE, url: ISSUE }, { text: '.' }])
    expect(slackPieces(`<${ISSUE}>`)).toEqual([{ text: ISSUE, url: ISSUE }])
    expect(slackPieces(`<${ISSUE}|>`)).toEqual([{ text: ISSUE, url: ISSUE }])
    expect(slackPieces(`*<${ISSUE}|a>*`)).toEqual([{ text: 'a', url: ISSUE, bold: true }])
  })

  it('leaves other text alone', () => {
    for (const text of ['2*3*4 = 24', '* a * b', '<b>x</b>', '<javascript:alert(1)|x>', 'a | b', '*open', '']) expect(slackPieces(text).map((p) => p.text).join('')).toBe(text)
    expect(slackPieces(`* a <${ISSUE}|b*c>`)).toEqual([{ text: '* a ' }, { text: 'b*c', url: ISSUE }])
  })
})

describe('what goes to the clipboard', () => {
  it('html keeps links, bold headings and lists, and escapes the rest', () => {
    expect(slackHtml(`*Done* (2)\n• <${ISSUE}?a=1&b=2|정산 & 검증>\n• <script>\n\n*막힌 것*\n• -`)).toBe(
      `<p><b>Done</b> (2)</p><ul><li><a href="${ISSUE}?a=1&amp;b=2">정산 &amp; 검증</a></li><li>&lt;script&gt;</li></ul><p><br></p><p><b>막힌 것</b></p><ul><li>-</li></ul>`,
    )
    expect(slackHtml(`<https://a.example/"onclick=x|t>`)).toBe('<p><a href="https://a.example/&quot;onclick=x">t</a></p>')
  })

  it('plain text puts the address after the title', () => {
    expect(slackPlain(`*Done*\n• <${ISSUE}|정산>\n• Run ${ISSUE}`)).toBe(`*Done*\n• 정산 ${ISSUE}\n• Run ${ISSUE}`)
  })
})
