// 설정 → 비서 세팅: 연결 · 답장 · 기억 · 안전 · 매일을 한 화면에서 켜는 온보딩.
import { Badge, Button, Switch, Textarea } from '@tting-task-manager/ui'
import * as React from 'react'
import type { BatchJob, StarterJob, StarterStep } from '../../api-types'
import { type MsgKey, t as tt, useT } from '../../i18n'
import { fillDraft } from '../../parts/draft'
import { StepMark } from '../../parts/StepMark'
import { act, useLatest } from '../../shell/data'
import { chatRoute, CONNECTIONS, go } from '../../shell/nav'
import { saveArgs } from '../trigger/job-args'
import { nextLabel, recurLabel } from '../trigger/recur'
import { SavedText, SettingsPage, SettingsRow, SettingsSection, TimeField } from './parts'
import { JOB_DEFAULTS, NEEDS, STARTER_JOBS, starterProgress } from './starter'
import { useSetter } from './useSettings'

const SCOPES = ['accounts', 'settings', 'jobs', 'outputs']

const LINKS: { id: StarterStep; label: MsgKey; hint: MsgKey }[] = [
  { id: 'calendar', label: 'starter.calendar', hint: 'starter.calendar_hint' },
  { id: 'mail', label: 'starter.mail', hint: 'starter.mail_hint' },
  { id: 'messenger', label: 'starter.messenger', hint: 'starter.messenger_hint' },
]

const WORDS: { id: 'about' | 'tone' | 'avoid'; path: string; label: MsgKey; hint: MsgKey; example: MsgKey }[] = [
  { id: 'about', path: 'profile.about', label: 'starter.about', hint: 'starter.about_hint', example: 'starter.about_example' },
  { id: 'tone', path: 'profile.tone', label: 'starter.tone', hint: 'starter.tone_hint', example: 'starter.tone_example' },
  { id: 'avoid', path: 'profile.avoid', label: 'starter.avoid', hint: 'starter.avoid_hint', example: 'starter.avoid_example' },
]

const SAFE: { label: MsgKey; hint: MsgKey }[] = [
  { label: 'starter.ask_send', hint: 'starter.ask_send_hint' },
  { label: 'starter.ask_pay', hint: 'starter.ask_pay_hint' },
]

const JOB_HINTS: Record<StarterJob, MsgKey> = { brief: 'starter.brief_hint', offers: 'starter.offers_hint', saved: 'starter.saved_hint', weekly: 'starter.weekly_hint' }

const EVENTS = { enabled: 'reminders.events.enabled', at: 'reminders.events.at' }

/** 있던 작업은 고쳐 둔 그대로 켜고 끄고, 없으면 처음 값으로 만든다 */
function switchJob(id: StarterJob, job: BatchJob | undefined, enabled: boolean) {
  if (job) return act('jobs.save', { ...saveArgs(job), enabled })
  const d = JOB_DEFAULTS[id]
  return act('jobs.save', { starter: id, title: tt(d.title), prompt: tt(d.prompt), recur: d.recur(), tools: d.tools, skip_empty: d.skip_empty, notify: true, enabled })
}

export function StarterPage() {
  const t = useT()
  const { data, busy, set } = useSetter()
  const state = useLatest('app.starter', {}, { scopes: SCOPES })
  const jobs = useLatest('jobs.list', {}, { scopes: ['jobs'] })
  const agents = useLatest('agents.overview', {})
  const [working, setWorking] = React.useState(false)
  if (!data || !state.data || !jobs.data) return null
  const { steps } = state.data
  const { done, total } = starterProgress(state.data)
  const events = data.reminders.events
  const jobOf = (id: StarterJob) => jobs.data?.items.find((j) => j.starter === id)
  const missing = (id: StarterStep) => {
    const need = NEEDS[id]
    return need && !steps[need] ? t(`starter.${need}_first`) : null
  }
  const reload = () => {
    state.reload()
    jobs.reload()
  }
  const during = async (work: () => Promise<unknown>) => {
    setWorking(true)
    await work()
    setWorking(false)
    reload()
  }
  const allDaily = events.enabled && STARTER_JOBS.every((id) => jobOf(id)?.enabled)
  const turnAllOn = () =>
    during(async () => {
      if (!events.enabled) await set(EVENTS.enabled, true)
      for (const id of STARTER_JOBS) if (!jobOf(id)?.enabled && !(await switchJob(id, jobOf(id), true))) return
    })
  const tryDraft = async () => {
    const s = await act('chat.create', { model: agents.data?.system_models.conversation })
    if (!s) return
    fillDraft(`room:${s.id}`, t('starter.draft_ask'))
    go(chatRoute(s.id))
  }
  const jobHint = (id: StarterJob) => {
    const j = jobOf(id)
    const when = recurLabel(j?.recur ?? JOB_DEFAULTS[id].recur())
    return [t(JOB_HINTS[id]), missing(id), [when, j?.enabled ? nextLabel(j.next_at) : null].filter(Boolean).join(' · ')].filter(Boolean).map((line, i) => <div key={i}>{line}</div>)
  }
  const jobRow = (id: StarterJob, n: number) => {
    const j = jobOf(id)
    return (
      <SettingsRow key={id} htmlFor={`starter-${id}`} leading={<StepMark n={n} done={steps[id]} />} label={t(JOB_DEFAULTS[id].title)} hint={jobHint(id)} data-starter={id}>
        {j ? (
          <Button size="sm" variant="ghost" onClick={() => go({ screen: 'trigger', tab: 'scheduler', ref: j.id })}>
            {t('common.edit')}
          </Button>
        ) : null}
        <Switch id={`starter-${id}`} checked={!!j?.enabled} disabled={working} onCheckedChange={(v) => void during(() => switchJob(id, j, v))} />
      </SettingsRow>
    )
  }
  return (
    <SettingsPage title={t('settings.menu.starter')} description={t('settings.menu_desc.starter')}>
      <p className="text-sub tabular-nums text-ink2" data-testid="starter-progress">
        {t('starter.progress', { n: done, total })}
      </p>
      <SettingsSection title={t('starter.group_connect')}>
        {LINKS.map((l, i) => (
          <SettingsRow key={l.id} leading={<StepMark n={i + 1} done={steps[l.id]} />} label={t(l.label)} hint={t(l.hint)} data-starter={l.id}>
            {steps[l.id] ? <Badge>{t('starter.connected')}</Badge> : null}
            <Button size="sm" variant={steps[l.id] ? 'ghost' : 'secondary'} onClick={() => go(CONNECTIONS)}>
              {steps[l.id] ? t('starter.manage') : t('starter.connect')}
            </Button>
          </SettingsRow>
        ))}
      </SettingsSection>
      <SettingsSection title={t('starter.group_reply')}>
        <SettingsRow
          leading={<StepMark n={4} done={steps.draft} />}
          label={t('starter.draft')}
          hint={steps.mail || steps.messenger ? t('starter.draft_hint') : t('starter.draft_needs')}
          data-starter="draft"
        >
          <Button size="sm" disabled={!steps.mail && !steps.messenger} onClick={() => void tryDraft()}>
            {t('starter.draft_go')}
          </Button>
        </SettingsRow>
      </SettingsSection>
      <SettingsSection title={t('starter.group_memory')} description={t('starter.group_memory_hint')}>
        {WORDS.map((w, i) => (
          <SettingsRow
            key={w.id}
            htmlFor={`starter-${w.id}`}
            leading={<StepMark n={5 + i} done={steps[w.id]} />}
            label={t(w.label)}
            hint={t(w.hint)}
            data-starter={w.id}
            below={
              <SavedText value={data.profile[w.id] ?? ''} onSave={(v) => set(w.path, v)}>
                {(p) => <Textarea id={`starter-${w.id}`} rows={3} maxLength={4000} placeholder={t(w.example)} {...p} />}
              </SavedText>
            }
          />
        ))}
      </SettingsSection>
      <SettingsSection title={t('starter.group_safe')}>
        {SAFE.map((s, i) => (
          <SettingsRow key={s.label} leading={<StepMark n={8 + i} done />} label={t(s.label)} hint={t(s.hint)}>
            <Badge>{t('starter.always_on')}</Badge>
          </SettingsRow>
        ))}
      </SettingsSection>
      <SettingsSection
        title={t('starter.group_daily')}
        description={t('starter.group_daily_hint')}
        actions={
          <Button size="sm" disabled={working || busy || allDaily} onClick={() => void turnAllOn()}>
            {t('starter.all_on')}
          </Button>
        }
      >
        {jobRow('brief', 10)}
        <SettingsRow
          htmlFor="starter-events"
          leading={<StepMark n={11} done={steps.events} />}
          label={t('starter.events')}
          hint={[t('starter.events_hint'), missing('events')].filter(Boolean).map((line) => <div key={line}>{line}</div>)}
          data-starter="events"
        >
          <TimeField label={t('starter.events_at')} value={events.at} disabled={busy || !events.enabled} onChange={(v) => void set(EVENTS.at, v)} />
          <Switch id="starter-events" checked={events.enabled} disabled={busy || working} onCheckedChange={(v) => void set(EVENTS.enabled, v)} />
        </SettingsRow>
        {jobRow('offers', 12)}
        {jobRow('saved', 13)}
        {jobRow('weekly', 14)}
      </SettingsSection>
    </SettingsPage>
  )
}
