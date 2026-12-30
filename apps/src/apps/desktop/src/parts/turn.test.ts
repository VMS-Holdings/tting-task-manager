// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import type { TurnItem } from '../api-types'
import { isReport, turnDetail, turnTitle, wordsOf } from './turn'

const item = (more: Partial<TurnItem>): TurnItem => ({
  kind: 'message',
  subject: 'tting:R1',
  title: 'The card has no close button',
  task: null,
  detail: null,
  at: null,
  route: { screen: 'today', key: 'R1' },
  ...more,
})

describe('feedback for the team in My turn', () => {
  it('has its own words and names no room', () => {
    const report = item({})
    expect(isReport(report)).toBe(true)
    expect(turnTitle(report)).toBe('The card has no close button')
    expect(turnDetail(report)).toBe('Feedback for the tting-task-manager team · written by AI')
    expect(turnDetail(item({ error: { key: null, message: 'x' } }))).toBe('Feedback for the tting-task-manager team · written by AI · not sent')
  })

  it('leaves messages and comments as they are', () => {
    const slack = item({ subject: 'slack:S1', detail: '#ads' })
    expect(isReport(slack)).toBe(false)
    expect(turnDetail(slack)).toBe('Slack message · To: #ads · written by AI')
    expect(wordsOf(item({ subject: 'figma:F1' })).send).toBe('today.turn_comment_post')
    expect(isReport(item({ kind: 'mail' }))).toBe(false)
  })
})
