// 플러그인 설치 · 업데이트 · 지우기와 권한 동의 대화상자 (권한은 설치 전에 보인다).
import { Badge, Banner, Button, DialogContent, Dialog, ListRow, Spinner, toast } from '@tting-task-manager/ui'
import * as React from 'react'
import type { PluginChoice, PluginInstallResult, PluginPermissions, PluginRequires } from '../../api-types'
import { tKey, useT } from '../../i18n'
import { scopeLabel } from '../../parts/plugin-grants'
import { act } from '../../shell/data'
import { go } from '../../shell/nav'
import { type Entry, placeOf } from './model'

type Kind = 'install' | 'update'
type Ask = Extract<PluginInstallResult, { status: 'consent_required' }>
type Answer = Pick<Ask, 'id'> & Partial<Pick<Ask, 'version' | 'consent'>>
interface Consent {
  ask: Ask
  kind: Kind
  accept: () => void
}
interface Choosing {
  items: PluginChoice[]
  pick: (id: string) => void
}

/** 파일에서 설치하는 동안의 `busy` */
export const FILE_BUSY = 'file:'

export function usePluginActions(onDone: () => void) {
  const [busy, setBusy] = React.useState<string | null>(null)
  const [consent, setConsent] = React.useState<Consent | null>(null)
  const [choosing, setChoosing] = React.useState<Choosing | null>(null)
  const t = useT()

  const finish = (r: Exclude<PluginInstallResult, Ask | { status: 'choose' }>, kind: Kind) => {
    setConsent(null)
    if (r.status === 'current') toast(t('plugins.up_to_date'), { level: 'info' })
    else toast(t(kind === 'install' ? 'plugins.installed_toast' : 'plugins.updated_toast', { version: r.version ?? '' }), { level: 'ok' })
    onDone()
    if (kind === 'install') go({ screen: 'plugins', key: r.id })
  }

  const run = async <R,>(key: string, job: () => Promise<R | undefined>, then: (r: R) => void) => {
    setBusy(key)
    const r = await job()
    setBusy(null)
    if (r !== undefined) then(r)
  }

  /** 고를 것이나 동의할 것이 있으면 창을 띄우고, 그 답을 붙여 같은 요청을 다시 보낸다 */
  const step = (key: string, kind: Kind, send: (answer?: Answer) => Promise<PluginInstallResult | undefined>, answer?: Answer): Promise<void> =>
    run(key, () => send(answer), (r) => {
      if (r.status === 'consent_required') setConsent({ ask: r, kind, accept: () => void step(key, kind, send, r) })
      else if (r.status === 'choose') setChoosing({ items: r.items, pick: (id) => (setChoosing(null), void step(key, kind, send, { id })) })
      else finish(r, kind)
    })

  const install = (e: Entry) =>
    step(e.key, 'install', (a) => act('plugins.install', { id: e.id, repo: e.from?.repo, version: a?.version, consent: a?.consent }))
  /** zip · tar.gz 파일이나 폴더에서 */
  const installFile = (path: string) => step(FILE_BUSY, 'install', (a) => act('plugins.install_file', { path, id: a?.id, consent: a?.consent }))
  const update = (id: string) => step(id, 'update', (a) => act('plugins.update', { id, consent: a?.consent }))
  const remove = (id: string) =>
    run(id, () => act('plugins.remove', { id }), () => {
      toast(t('plugins.removed_toast'), { level: 'ok' })
      onDone()
    })
  const toggle = (id: string, enabled: boolean) => run(id, () => act('plugins.toggle', { id, enabled }), onDone)

  const dialog = (
    <>
      <ChooseDialog choosing={choosing} onCancel={() => setChoosing(null)} />
      <ConsentDialog consent={consent} busy={busy !== null} onCancel={() => setConsent(null)} />
    </>
  )
  return { busy, install, installFile, update, remove, toggle, dialog }
}

/** 설치하는 동안 단추 안에 보이는 것 (이름은 스피너가 읽어 준다) */
export function Installing() {
  const t = useT()
  return (
    <>
      <Spinner label={t('plugins.installing')} className="size-3.5" />
      <span aria-hidden>{t('plugins.installing')}</span>
    </>
  )
}

/** 고른 파일에 플러그인이 여럿일 때 하나를 고른다 */
function ChooseDialog({ choosing, onCancel }: { choosing: Choosing | null; onCancel: () => void }) {
  const t = useT()
  if (!choosing) return null
  return (
    <Dialog open onOpenChange={(o) => !o && onCancel()}>
      <DialogContent title={t('plugins.choose_title')} description={t('plugins.choose_description')} closeLabel={t('plugins.close')}>
        <div className="divide-y divide-line rounded-lg border border-line" data-testid="plugin-choices">
          {choosing.items.map((c) => (
            <ListRow key={c.id} title={c.name} subtitle={c.description ?? undefined} meta={<span className="tabular-nums">{c.version}</span>} onClick={() => choosing.pick(c.id)} />
          ))}
        </div>
      </DialogContent>
    </Dialog>
  )
}

function ConsentDialog({ consent, busy, onCancel }: { consent: Consent | null; busy: boolean; onCancel: () => void }) {
  const t = useT()
  if (!consent) return null
  const { ask, kind, accept } = consent
  const place = placeOf(ask.from)
  return (
    <Dialog open onOpenChange={(o) => !o && onCancel()}>
      <DialogContent
        title={t('plugins.consent.title', { name: ask.name, version: ask.version })}
        description={t('plugins.consent.description')}
        closeLabel={t('plugins.close')}
        footer={
          <>
            <Button variant="secondary" onClick={onCancel}>
              {t('common.cancel')}
            </Button>
            <Button variant="primary" disabled={busy} onClick={accept} data-testid="plugin-consent-accept">
              {busy && kind === 'install' ? <Installing /> : t(kind === 'install' ? 'plugins.consent.accept_install' : 'plugins.consent.accept_update')}
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-4">
          {place ? (
            <Banner tone="warn" title={t('plugins.consent.outside', { place })}>
              {t(ask.kept_data ? 'plugins.consent.outside_kept' : 'plugins.consent.outside_hint')}
            </Banner>
          ) : null}
          <PermissionList permissions={ask.permissions} requires={ask.requires} />
        </div>
      </DialogContent>
    </Dialog>
  )
}

/** 권한 · 요구 목록 (동의 대화상자 · 상세 정보 같이 쓴다) */
export function PermissionList({ permissions, requires }: { permissions?: PluginPermissions; requires?: PluginRequires }) {
  const t = useT()
  const rows: { label: string; items: string[]; code?: boolean }[] = [
    { label: t('plugins.perm.network'), items: (permissions?.network ?? []).map((h) => (h === '*' ? t('plugins.perm.network_any') : h)) },
    { label: t('plugins.perm.filesystem'), items: (permissions?.filesystem ?? []).map((f) => tKey(`plugins.perm.fs_${f.replace(':', '_')}`)) },
    { label: t('plugins.perm.run'), items: permissions?.run ?? [], code: true },
    { label: t('plugins.perm.app'), items: (permissions?.app ?? []).map(scopeLabel) },
    { label: t('plugins.perm.plugins'), items: (requires?.plugins ?? []).map((p) => p.id), code: true },
    { label: t('plugins.perm.mcp'), items: (requires?.mcp ?? []).map((m) => m.provider) },
  ].filter((r) => r.items.length > 0)
  if (!rows.length) return <p className="text-sub text-ink2">{t('plugins.perm.none')}</p>
  return (
    <ul className="flex flex-col gap-3">
      {rows.map((r) => (
        <li key={r.label} className="flex flex-col gap-1">
          <span className="text-sub font-medium text-ink">{r.label}</span>
          <span className="flex flex-wrap gap-1">
            {r.items.map((i) => (
              <Badge key={i} tone="outline" className={r.code ? 'font-mono' : undefined}>
                {i}
              </Badge>
            ))}
          </span>
        </li>
      ))}
    </ul>
  )
}
