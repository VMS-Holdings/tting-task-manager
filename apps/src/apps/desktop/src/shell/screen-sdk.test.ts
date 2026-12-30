// @vitest-environment jsdom
// 화면을 글로 읽고 누르는 스크립트(parts/read-screen.js). 실제 배치(가려짐 · 스크롤)는 e2e 가 본다.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { actOn, labelOf, readScreen } from '../parts/read-screen'

const page = (html: string): HTMLElement => {
  document.body.innerHTML = html
  return document.body
}
const read = (html: string, options = {}) => readScreen(page(html), { prefix: 'a', ...options }).text.split('\n')
const refIn = (text: string, name: string): string => {
  const line = text.split('\n').find((l) => l.includes(`"${name}"`))
  return /\[(\w+)\]/.exec(line ?? '')?.[1] ?? ''
}

afterEach(() => (document.body.innerHTML = ''))

describe('reading the screen', () => {
  it('names what can be pressed and says which one is chosen', () => {
    const got = read(`<h1>가계부</h1><div role="tablist"><button role="tab" aria-selected="true">내역</button><button role="tab">예산</button></div>
      <label>금액 <input value="12000"></label><button aria-label="추가"><svg></svg></button><button disabled>삭제</button>
      <select aria-label="분류"><option>식비</option><option selected>교통</option></select>
      <label><input type="checkbox" checked> 고정 지출</label>`)
    expect(got.map((l) => l.replace(/\[a\d+\]/, '[a]'))).toEqual([
      '# 가계부',
      'tab "내역" [a] selected',
      'tab "예산" [a]',
      'textbox "금액" [a] = "12000"',
      'button "추가" [a]',
      'button "삭제" [a] disabled',
      'select "분류" [a] = "교통" (options: 식비, 교통)',
      'checkbox "고정 지출" [a] checked',
    ])
  })

  it('joins a short row into one line and keeps table cells apart', () => {
    expect(read('<ul><li><div>점심</div><div>12,000원</div></li><li><div>버스</div><div>1,500원</div></li></ul>')).toEqual(['점심 · 12,000원', '버스 · 1,500원'])
    expect(read('<table><tr><th>날짜</th><th>금액</th></tr><tr><td>12/30</td><td><button>수정</button></td></tr></table>').map((l) => l.replace(/ \[a\d+\]/, ''))).toEqual([
      '| 날짜 | 금액 |',
      '| 12/30 | 수정 |',
      'button "수정"',
    ])
  })

  it('leaves out what is not shown', () => {
    expect(read('<p>보임</p><p hidden>숨김</p><p style="display:none">숨김</p><p style="visibility:hidden">숨김</p><p aria-hidden="true">숨김</p><details><summary>더 보기</summary><p>접힘</p></details>').map((l) => l.replace(/ \[a\d+\]/, ''))).toEqual(['보임', 'button "더 보기" collapsed'])
  })

  it('never reads a private part, a password or a card number', () => {
    const got = read('<div data-tting-private>880101-1234567</div><button><span data-tting-private>1234</span>열기</button><input type="password" value="hunter2" aria-label="암호"><input autocomplete="cc-number" value="4111" aria-label="카드">').join('\n')
    expect(got).toContain('(private: not shown to the assistant)')
    expect(got).toContain('"암호"')
    for (const secret of ['880101', '1234', 'hunter2', '4111']) expect(got).not.toContain(secret)
  })

  it('reads only the dialog when one covers the screen', () => {
    expect(read('<button>뒤</button><div role="dialog" aria-modal="true" aria-label="지울까요?"><button>지우기</button></div>').map((l) => l.replace(/ \[a\d+\]/, ''))).toEqual(['dialog "지울까요?" covers the screen', 'button "지우기"'])
  })

  it('puts no numbers without a prefix, and finds lines by text', () => {
    const rows = Array.from({ length: 300 }, (_, i) => `<li><button>항목 ${i}</button></li>`).join('')
    expect(readScreen(page(rows)).text).not.toContain('[')
    expect(read(rows, { find: '항목 277' }).map((l) => l.replace(/ \[a\d+\]/, ''))).toEqual(['button "항목 277"'])
    const cut = read(rows, { max: 500 })
    expect(cut.join('\n').length).toBeLessThan(560)
    expect(cut.at(-1)).toMatch(/more lines not included/)
  })

  it('takes a pointer cursor as something to press', () => {
    expect(read('<div style="cursor:pointer"><span>12월 식비</span></div>').map((l) => l.replace(/ \[a\d+\]/, ''))).toEqual(['clickable "12월 식비"'])
  })
})

describe('acting on the screen', () => {
  it('presses by number, and the number stays after a redraw', async () => {
    const body = page('<button>저장</button>')
    const ref = refIn(readScreen(body, { prefix: 'b' }).text, '저장')
    const button = body.querySelector('button')!
    const kinds: string[] = []
    for (const k of ['pointerdown', 'mousedown', 'click']) button.addEventListener(k, (e) => kinds.push(`${e.type}:${e.isTrusted}`))
    button.insertAdjacentHTML('beforebegin', '<button>새 단추</button>')
    expect(labelOf(ref)).toBe('저장')
    await actOn(ref, 'press')
    expect(kinds.filter((k) => k.startsWith('click'))).toEqual(['click:false'])
    button.remove()
    await expect(actOn(ref, 'press')).rejects.toThrow(/read the screen again/)
  })

  it('fills fields the way a person types, without taking the focus', async () => {
    const body = page('<input aria-label="메모"><select aria-label="분류"><option value="f">식비</option><option value="t">교통</option></select><form><input aria-label="검색"></form>')
    const text = readScreen(body, { prefix: 'a' }).text
    const heard = vi.fn()
    body.addEventListener('input', (e) => heard((e.target as HTMLInputElement).value))
    await actOn(refIn(text, '메모'), 'fill', '점심')
    await actOn(refIn(text, '분류'), 'fill', '교통')
    expect(heard.mock.calls).toEqual([['점심'], ['t']])
    expect(document.activeElement).toBe(body)
    const sent = vi.fn((e: Event) => e.preventDefault())
    body.querySelector('form')!.addEventListener('submit', sent)
    await actOn(refIn(text, '검색'), 'enter', '12월')
    expect(sent).toHaveBeenCalledOnce()
    await expect(actOn(refIn(text, '분류'), 'fill', '없는 분류')).rejects.toThrow(/no such option/)
  })

  it('refuses private fields, disabled buttons and things that are not fields', async () => {
    const body = page('<input type="password" aria-label="암호"><button disabled>삭제</button><button>열기</button>')
    const text = readScreen(body, { prefix: 'a' }).text
    await expect(actOn(refIn(text, '암호'), 'fill', 'x')).rejects.toThrow(/private/)
    await expect(actOn(refIn(text, '삭제'), 'press')).rejects.toThrow(/disabled/)
    await expect(actOn(refIn(text, '열기'), 'fill', 'x')).rejects.toThrow(/not a field/)
  })
})
