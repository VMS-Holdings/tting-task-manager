// 설정 → 연결의 「메일 프로필」: 받는 계정을 묶는다. 고르는 것은 메일 화면의 메일함 위에서 한다.
import { AlertDialog, Button, Checkbox, Dialog, DialogContent, Field, IconButton, Input } from '@tting-task-manager/ui'
import { Pencil, Plus, Trash2 } from 'lucide-react'
import * as React from 'react'
import type { MailInbox, MailProfile } from '../../api-types'
import { useT } from '../../i18n'
import { useLatest } from '../../shell/data'
import { SettingsBlock, SettingsRow, SettingsSection } from './parts'
import { useSetter } from './useSettings'

/** 서버의 PROFILE_CHARS 와 같다 */
const NAME_MAX = 30

/** 받는 계정이 둘 이상일 때 보인다. `focus` 면 이 칸이 보이게 내린다 */
export function MailProfiles({ focus }: { focus: boolean }) {
  const t = useT()
  const { data, busy, set } = useSetter()
  const inboxes = useLatest('mail.boxes', {}, { scopes: ['accounts'] }).data?.items ?? []
  const [editing, setEditing] = React.useState<{ was?: MailProfile } | null>(null)
  const [del, setDel] = React.useState<MailProfile | null>(null)
  const top = React.useRef<HTMLDivElement>(null)
  const profiles = data?.mail.profiles ?? []
  const visible = inboxes.length > 1 || (inboxes.length > 0 && profiles.length > 0)
  React.useEffect(() => {
    if (focus && visible) top.current?.scrollIntoView({ block: 'start' })
  }, [focus, visible])
  if (!visible) return null
  const names = (p: MailProfile) => inboxes.filter((i) => p.accounts.includes(i.key)).map((i) => i.name)
  const save = async (was: MailProfile | undefined, next: MailProfile) => {
    if (await set('mail.profiles', was ? profiles.map((p) => (p.name === was.name ? next : p)) : [...profiles, next])) setEditing(null)
  }

  return (
    <div ref={top} className="scroll-mt-6" data-testid="mail-profiles">
      <SettingsSection
        title={t('settings.mail.profiles')}
        description={t('settings.mail.profiles_hint')}
        actions={
          <Button size="sm" variant="secondary" onClick={() => setEditing({})}>
            <Plus />
            {t('settings.mail.profile_new')}
          </Button>
        }
      >
        {profiles.length ? (
          profiles.map((p) => (
            <SettingsRow key={p.name} data-profile={p.name} label={p.name} hint={names(p).join(' · ') || t('mail.all_accounts')}>
              <IconButton label={t('common.edit')} onClick={() => setEditing({ was: p })}>
                <Pencil />
              </IconButton>
              <IconButton label={t('common.delete')} onClick={() => setDel(p)}>
                <Trash2 />
              </IconButton>
            </SettingsRow>
          ))
        ) : (
          <SettingsBlock className="text-meta text-ink2">{t('settings.mail.profiles_empty')}</SettingsBlock>
        )}
      </SettingsSection>
      {editing ? <ProfileDialog was={editing.was} taken={profiles.filter((p) => p.name !== editing.was?.name).map((p) => p.name)} inboxes={inboxes} busy={busy} onSave={(p) => void save(editing.was, p)} onClose={() => setEditing(null)} /> : null}
      <AlertDialog
        open={!!del}
        onOpenChange={(o) => !o && setDel(null)}
        title={t('settings.mail.profile_delete_title', { name: del?.name ?? '' })}
        description={t('settings.mail.profile_delete_body')}
        confirmLabel={t('common.delete')}
        cancelLabel={t('common.cancel')}
        danger
        onConfirm={() => void set('mail.profiles', profiles.filter((p) => p.name !== del?.name))}
      />
    </div>
  )
}

function ProfileDialog({ was, taken, inboxes, busy, onSave, onClose }: { was?: MailProfile; taken: string[]; inboxes: MailInbox[]; busy: boolean; onSave: (p: MailProfile) => void; onClose: () => void }) {
  const t = useT()
  const id = React.useId()
  const [name, setName] = React.useState(was?.name ?? '')
  const [accounts, setAccounts] = React.useState(() => inboxes.filter((i) => was?.accounts.includes(i.key)).map((i) => i.key))
  const next = name.trim()
  const used = taken.some((x) => x.toLowerCase() === next.toLowerCase())
  const ready = !!next && !used && accounts.length > 0 && !busy
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent title={t(was ? 'settings.mail.profile_edit' : 'settings.mail.profile_new')} closeLabel={t('common.close')} width="sm">
        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault()
            if (ready) onSave({ name: next, accounts })
          }}
        >
          <Field label={t('settings.mail.profile_name')} error={used ? t('settings.mail.profile_taken') : undefined} htmlFor={`${id}-name`}>
            <Input id={`${id}-name`} autoFocus value={name} maxLength={NAME_MAX} placeholder={t('settings.mail.profile_name_hint')} onChange={(e) => setName(e.target.value)} />
          </Field>
          <fieldset className="flex flex-col">
            <legend className="mb-1 text-meta font-medium text-ink2">{t('settings.mail.profile_accounts')}</legend>
            {inboxes.map((i) => (
              <label key={i.key} className="flex min-h-8 cursor-default items-center gap-2 text-body text-ink">
                <Checkbox checked={accounts.includes(i.key)} onCheckedChange={(on) => setAccounts(on === true ? [...accounts, i.key] : accounts.filter((a) => a !== i.key))} />
                <span className="min-w-0 truncate">{i.name}</span>
                {i.email ? <span className="min-w-0 flex-1 truncate text-meta text-ink2">{i.email}</span> : null}
              </label>
            ))}
          </fieldset>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={onClose}>
              {t('common.cancel')}
            </Button>
            <Button type="submit" variant="primary" disabled={!ready}>
              {t('common.save')}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
