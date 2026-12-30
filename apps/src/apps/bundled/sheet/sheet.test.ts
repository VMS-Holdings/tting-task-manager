import { describe, expect, it } from 'vitest'
import { calculator, colName, parseCsv, squared, toCsv } from './sheet'

describe('sheet', () => {
  it('따옴표 안의 쉼표 · 줄바꿈 · 겹따옴표를 지켜 읽고, 다시 쓰면 같은 글이다', () => {
    const text = 'name,note\n"Kim, J","said ""hi""\nand left"\n'
    const grid = parseCsv(text)
    expect(grid).toEqual([
      ['name', 'note'],
      ['Kim, J', 'said "hi"\nand left'],
    ])
    expect(toCsv(grid)).toBe(text)
  })

  it('끝 줄바꿈이 없어도, CRLF 여도 같은 줄 수다', () => {
    expect(parseCsv('a,b\r\n1,2')).toEqual([
      ['a', 'b'],
      ['1', '2'],
    ])
    expect(parseCsv('')).toEqual([])
  })

  it('줄마다 칸 수를 맞춘다', () => {
    expect(squared([['a'], ['1', '2', '3']])).toEqual([
      ['a', '', ''],
      ['1', '2', '3'],
    ])
    expect(squared([])).toEqual([['']])
  })

  it('열 이름은 A 부터 Z 다음 AA 다', () => {
    expect([0, 25, 26, 27].map(colName)).toEqual(['A', 'Z', 'AA', 'AB'])
  })

  it('범위 수식을 계산하고, 글과 빈 칸은 건너뛴다', () => {
    const grid = [
      ['day', 'n'],
      ['mon', '10'],
      ['tue', '5.5'],
      ['wed', ''],
      ['sum', '=SUM(B2:B4)'],
      ['avg', '=avg(b2:b4)'],
      ['max', '=MAX(B2:B4)'],
      ['bad', '=NOPE(1)'],
    ]
    const at = calculator(grid)
    expect(at(4, 1)).toBe('15.5')
    expect(at(5, 1)).toBe('7.75')
    expect(at(6, 1)).toBe('10')
    expect(at(7, 1)).toBe('#?')
    expect(at(1, 0)).toBe('mon')
  })

  it('서로 물린 수식은 끝없이 돌지 않는다', () => {
    const grid = [['=SUM(B1:B1)', '=SUM(A1:A1)']]
    expect(calculator(grid)(0, 0)).toBe('#∞')
  })
  it('칸 중간의 따옴표는 글자로 읽는다', () => {
    expect(parseCsv('Monitor 27",300\nDesk,120\n')).toEqual([
      ['Monitor 27"', '300'],
      ['Desk', '120'],
    ])
  })

  it('줄이 아주 많거나 범위가 표보다 커도 멈추지 않는다', () => {
    const grid = squared(Array.from({ length: 70_000 }, (_, i) => [i === 0 ? '=MAX(A2:A999999999)' : String(i)]))
    expect(calculator(grid)(0, 0)).toBe('69999')
    const wide = Array.from({ length: 100 }, () => Array.from({ length: 8 }, (_, c) => (c === 0 ? '1' : `=SUM(${colName(c - 1)}1:${colName(c - 1)}100)`)))
    expect(calculator(wide)(0, 7)).toBe('100000000000000')
  })
})
