import { describe, expect, it } from 'vitest'
import type { StarterState } from '../../api-types'
import { toLocal } from '../trigger/time'
import { JOB_DEFAULTS, STARTER_JOBS, starterProgress } from './starter'

const steps = (on: boolean): StarterState['steps'] => ({ calendar: on, mail: on, messenger: on, draft: on, about: on, tone: on, avoid: on, brief: on, events: on, offers: on, saved: on, weekly: on })

describe('assistant setup', () => {
  it('counts the two safety steps that are always on', () => {
    expect(starterProgress({ show: true, steps: steps(false) })).toEqual({ done: 2, total: 14 })
    expect(starterProgress({ show: true, steps: { ...steps(false), tone: true } }).done).toBe(3)
    expect(starterProgress({ show: false, steps: steps(true) })).toEqual({ done: 14, total: 14 })
  })

  it('starts the jobs at the hour of this computer', () => {
    const local = (id: 'brief' | 'saved' | 'weekly') => {
      const r = JOB_DEFAULTS[id].recur()
      return r.kind === 'weekly' ? toLocal(r.weekdays, r.at_minute) : null
    }
    expect(local('brief')).toEqual({ weekdays: [0, 1, 2, 3, 4, 5, 6], minute: 8 * 60 })
    expect(local('saved')).toEqual({ weekdays: [0, 1, 2, 3, 4, 5, 6], minute: 21 * 60 })
    expect(local('weekly')).toEqual({ weekdays: [0], minute: 21 * 60 })
    expect(JOB_DEFAULTS.offers.recur()).toEqual({ kind: 'every', minutes: 60 })
  })

  it('stays quiet about nothing only for the jobs that look for something', () => {
    expect(STARTER_JOBS.filter((id) => JOB_DEFAULTS[id].skip_empty)).toEqual(['offers', 'saved'])
  })
})
