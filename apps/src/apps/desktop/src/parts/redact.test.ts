// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { bytesIn, limitFor, pixels } from './redact'

describe('redact', () => {
  it('covers the whole box, and a little more at every edge', () => {
    expect(pixels([0.25, 0.5, 0.5, 0.25], 1000, 400)).toEqual([248, 198, 504, 104])
    // 비율은 천분의 일까지 적힌다. 반올림으로 안쪽으로 밀려도 덮는다
    const [x, , w] = pixels([0.333, 0, 0.333, 1], 1600, 900)
    expect(x).toBeLessThanOrEqual(0.3325 * 1600)
    expect(x + w).toBeGreaterThanOrEqual(0.6665 * 1600)
  })

  it('stays inside the picture', () => {
    expect(pixels([0, 0, 1, 1], 640, 480)).toEqual([0, 0, 640, 480])
  })

  it('keeps every picture, and all of them together, within what tting.ai takes', () => {
    expect(limitFor(1)).toBe(900 * 1024)
    expect(limitFor(3)).toBe(900 * 1024)
    expect(limitFor(4) * 4).toBeLessThanOrEqual(3 * 1024 * 1024)
  })

  it('counts the bytes behind base64', () => {
    for (const s of ['a', 'ab', 'abc', 'abcd']) expect(bytesIn(btoa(s))).toBe(s.length)
  })
})
