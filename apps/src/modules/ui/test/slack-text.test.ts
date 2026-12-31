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

  it.each([
    ['https://en.wikipedia.org/wiki/Merge_(SQL)', ''],
    ['https://en.wikipedia.org/wiki/Merge_(SQL)', '.'],
    [ISSUE, ')'],
    [ISSUE, ').'],
  ])('a bare link keeps the parentheses it opened: %s%s', (url, after) => {
    expect(slackPieces(url + after)).toEqual([{ text: url, url }, ...(after ? [{ text: after }] : [])])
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
    expect(slackPlain(`*Done*\n• <${ISSUE}|정산>\n• Run ${ISSUE}`)).toBe(`Done\n• 정산 ${ISSUE}\n• Run ${ISSUE}`)
  })

  it('html turns backticks into code, but not inside a bare address', () => {
    expect(slackHtml(`• <${ISSUE}|fix \`a<b\`> \`x\` \`y`)).toBe(`<ul><li><a href="${ISSUE}">fix <code>a&lt;b</code></a> <code>x</code> \`y</li></ul>`)
    expect(slackHtml('https://a.example/`b`')).toBe('<p><a href="https://a.example/`b`">https://a.example/`b`</a></p>')
  })

  // Slack 에 실제로 붙여 보고 정한 것: 일반 글이 마크다운으로 보이면 Slack 은 함께 넣은 html 을 버린다
  it.each([
    ['`foo()` in `a.ts`', 'foo() in a.ts'],
    ['__init__.py and _this_ (_that_)', '\u2060__init__.py and \u2060_this_ (\u2060_that_)'],
    ['**big** "*two words*" ~gone~ ~~all~~', '∗∗big∗∗ "∗two words∗" ∼gone∼ ∼∼all∼∼'],
    ['[t](https://a.example)', '[t]\u2060(https://a.example)'],
    ['# title', '\u2060# title'],
    ['• > quote', '• \u2060> quote'],
    ['---', '\u2060---'],
    ['  - [ ] todo', '  \u2060- [ ] todo'],
    ['1. one', '\u20601. one'],
  ])('plain text does not read as markdown: %s', (text, plain) => {
    expect(slackPlain(text)).toBe(plain)
  })

  it.each(['snake_case_name', '2*3*4 = 24', '*.txt and *.md', '10~20일, 30~40일', '#419 고치기', '설정 > 연결', 'a | b', `https://a.example/_b_/*c*#d`])('plain text leaves %s as it is', (text) => {
    expect(slackPlain(text)).toBe(text)
  })
})
