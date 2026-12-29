// 설정 → 리모트: 폰 · 웹의 tting 에서 이 컴퓨터를 보고 시키게 켠다. 켜 둔 동안 통신 기록이 tting 서버에 최대 1일 남는다.
import * as React from 'react'
import { AppWindow, Plus, X } from 'lucide-react'
import { Button, IconButton, Input, Status, Switch, type Tone } from '@tting-task-manager/ui'
import { inTauri, pickProgram } from '../../api'
import type { RemoteStatus } from '../../api-types'
import { useT } from '../../i18n'
import { act, useLatest } from '../../shell/data'
import { SettingsPage, SettingsRow, SettingsSection } from './parts'
import { useSetter } from './useSettings'

const ENABLED = 'remote.enabled'
const LOCK = 'remote.buttons.lock'
const SOUND = 'remote.buttons.sound'
const TONES: Record<RemoteStatus['state'], Tone> = { off: 'idle', login_required: 'warn', connecting: 'accent', online: 'ok', unavailable: 'warn' }

export function RemotePage() {
  const t = useT()
  const { busy, set } = useSetter()
  const s = useLatest('remote.status', {}, { scopes: ['remote', 'settings', 'tting', 'accounts'] }).data
  if (!s) return null
  return (
    <SettingsPage title={t('settings.menu.remote')} description={t('settings.remote.description')}>
      <SettingsSection>
        <SettingsRow htmlFor="remote-enabled" label={t('settings.remote.enable')} hint={t('settings.remote.notice')}>
          <Switch id="remote-enabled" checked={s.enabled} disabled={busy} onCheckedChange={(v) => void set(ENABLED, v)} />
        </SettingsRow>
        <SettingsRow label={s.name ?? t('settings.remote.this_computer')} hint={s.name ? t('settings.remote.name_hint') : undefined}>
          <span role="status" data-remote-state={s.state}>
            <Status tone={TONES[s.state]} pulse={s.state === 'connecting'} label={t(`settings.remote.state.${s.state}`)} />
          </span>
        </SettingsRow>
      </SettingsSection>
      {s.claude_code || s.terminal_approvals ? <TerminalSection remote={s.enabled} on={s.terminal_approvals} /> : null}
      <ButtonsSection />
    </SettingsPage>
  )
}

function TerminalSection({ remote, on }: { remote: boolean; on: boolean }) {
  const t = useT()
  const [busy, setBusy] = React.useState(false)
  const change = async (next: boolean) => {
    setBusy(true)
    await act('remote.set_terminal_approvals', { on: next })
    setBusy(false)
  }
  return (
    <SettingsSection title={t('settings.remote.terminal')}>
      <SettingsRow htmlFor="remote-terminal" label={t('settings.remote.terminal_enable')} hint={t('settings.remote.terminal_notice')}>
        <Switch id="remote-terminal" checked={on} disabled={busy || !(remote || on)} onCheckedChange={(v) => void change(v)} />
      </SettingsRow>
    </SettingsSection>
  )
}

function ButtonsSection() {
  const t = useT()
  const { busy, set } = useSetter()
  const [typing, setTyping] = React.useState<string | null>(null)
  const b = useLatest('buttons.setup', {}, { scopes: ['remote', 'settings'] }).data
  if (!b) return null
  const add = (path: string) => act('buttons.add_app', { path })
  const pick = async () => {
    if (!inTauri) return setTyping('')
    const path = await pickProgram()
    if (path) await add(path)
  }
  const submit = async (e: React.FormEvent) => {
    e.preventDefault()
    if (typing?.trim() && (await add(typing.trim()))) setTyping(null)
  }
  return (
    <SettingsSection title={t('settings.remote.buttons')} description={t('settings.remote.buttons_hint')}>
      <SettingsRow htmlFor="remote-lock" label={t('settings.remote.button_lock')}>
        <Switch id="remote-lock" checked={b.lock} disabled={busy} onCheckedChange={(v) => void set(LOCK, v)} />
      </SettingsRow>
      <SettingsRow htmlFor="remote-sound" label={t('settings.remote.button_sound')}>
        <Switch id="remote-sound" checked={b.sound} disabled={busy} onCheckedChange={(v) => void set(SOUND, v)} />
      </SettingsRow>
      <SettingsRow
        label={t('settings.remote.apps')}
        hint={t('settings.remote.apps_hint')}
        below={
          b.apps.length || typing !== null ? (
            <>
              {b.apps.length ? (
                <ul className="flex flex-col gap-1">
                  {b.apps.map((a) => (
                    <li key={a.id} data-remote-app={a.name} className="flex min-w-0 items-center gap-2">
                      <AppWindow className="size-4 shrink-0 text-ink2" />
                      <span className="shrink-0 text-sub text-ink">{a.name}</span>
                      <span className="min-w-0 flex-1 truncate font-mono text-meta text-ink2">{a.path}</span>
                      <IconButton label={t('settings.remote.app_remove', { name: a.name })} onClick={() => void act('buttons.remove_app', { id: a.id })}>
                        <X />
                      </IconButton>
                    </li>
                  ))}
                </ul>
              ) : null}
              {typing === null ? null : (
                <form onSubmit={(e) => void submit(e)} className="flex items-center gap-2">
                  <Input autoFocus className="flex-1 font-mono" value={typing} onChange={(e) => setTyping(e.target.value)} spellCheck={false} aria-label={t('settings.remote.app_path')} placeholder={t('settings.remote.app_path')} />
                  <Button type="submit" disabled={!typing.trim()}>
                    {t('common.add')}
                  </Button>
                  <Button variant="ghost" onClick={() => setTyping(null)}>
                    {t('common.cancel')}
                  </Button>
                </form>
              )}
            </>
          ) : undefined
        }
      >
        <Button size="sm" variant="secondary" onClick={() => void pick()}>
          <Plus />
          {t('settings.remote.app_add')}
        </Button>
      </SettingsRow>
    </SettingsSection>
  )
}
