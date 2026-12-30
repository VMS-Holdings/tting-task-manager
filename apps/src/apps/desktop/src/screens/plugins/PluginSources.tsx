// 플러그인을 더 받는 곳: GitHub 저장소 등록과 그 플러그인 설치, 파일 · 폴더에서 설치. 플러그인 화면의 「플러그인 추가」 창과 설정 → 플러그인이 같이 쓴다.
import { AlertDialog, Badge, Button, ErrorLine, Field, IconButton, Input, ListRow, SkeletonList, Spinner } from '@tting-task-manager/ui'
import { FileArchive, FolderOpen, Plus, Trash2 } from 'lucide-react'
import * as React from 'react'
import { call, errorText, inTauri, pickArchive, pickFolder, rpcErrorText } from '../../api'
import type { PluginSource } from '../../api-types'
import { useT } from '../../i18n'
import { act } from '../../shell/data'
import { CONNECTIONS, go } from '../../shell/nav'
import { SettingsBlock, SettingsRow, SettingsSection } from '../settings/parts'
import { FILE_BUSY, Installing, usePluginActions } from './actions'
import type { Entry } from './model'
import { InstallButton } from './PluginsScreen'
import { usePluginData } from './usePluginData'

type Actions = ReturnType<typeof usePluginActions>

const REPO_EXAMPLE = 'https://github.com/owner/name'
const NO_ACCESS = 'server.error.plugin_source_no_access'

export function PluginSources() {
  const t = useT()
  const { catalog, entries, reload } = usePluginData()
  const actions = usePluginActions(reload)
  const official = catalog.data?.registry.repo
  const of = (repo?: string) => entries.filter((e) => e.catalog && e.from?.repo === repo)
  return (
    <>
      <SettingsSection title={t('plugins.sources')}>
        <SettingsBlock>
          <AddSource onAdded={reload} />
        </SettingsBlock>
        {catalog.error && !catalog.data ? (
          <SettingsBlock>
            <ErrorLine onRetry={catalog.reload} retryLabel={t('common.retry')}>
              {catalog.error}
            </ErrorLine>
          </SettingsBlock>
        ) : null}
        {!catalog.data && !catalog.error ? <SkeletonList rows={2} className="px-4 py-3" /> : null}
        {(catalog.data?.sources ?? []).map((s) => (
          <SourceRow key={s.repo} source={s} entries={of(s.repo)} actions={actions} onChanged={reload} />
        ))}
        {official ? (
          <SettingsRow label={<RepoName repo={official} badge={t('plugins.source_official')} />} hint={t('plugins.source_count', { n: of().length })} data-source={official} />
        ) : null}
      </SettingsSection>
      <FromFile actions={actions} />
      {actions.dialog}
    </>
  )
}

const RepoName = ({ repo, badge }: { repo: string; badge?: string | null }) => (
  <span className="flex min-w-0 flex-wrap items-center gap-1.5">
    <span className="break-all">{repo}</span>
    {badge ? <Badge>{badge}</Badge> : null}
  </span>
)

function AddSource({ onAdded }: { onAdded: () => void }) {
  const t = useT()
  const [address, setAddress] = React.useState('')
  const [busy, setBusy] = React.useState(false)
  const [error, setError] = React.useState<unknown>(null)
  const add = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!address.trim() || busy) return
    setBusy(true)
    setError(null)
    try {
      await call('plugins.add_source', { address })
      setAddress('')
      onAdded()
    } catch (e) {
      setError(e)
    }
    setBusy(false)
  }
  return (
    <form onSubmit={(e) => void add(e)} className="flex flex-col gap-3" data-testid="plugin-add-source">
      <Field label={t('plugins.source_address')} hint={t('plugins.source_address_hint')} htmlFor="plugin-source-address">
        <div className="flex items-center gap-2">
          <Input
            id="plugin-source-address"
            className="min-w-0 flex-1"
            value={address}
            placeholder={REPO_EXAMPLE}
            spellCheck={false}
            autoComplete="off"
            onChange={(e) => (setAddress(e.target.value), setError(null))}
          />
          <Button type="submit" variant="primary" disabled={!address.trim() || busy} aria-busy={busy || undefined}>
            {busy ? <Spinner label={t('plugins.source_adding')} className="size-3.5" /> : <Plus />}
            {t('plugins.source_add')}
          </Button>
        </div>
      </Field>
      {error ? <SourceError text={errorText(error)} code={keyOf(error)} /> : null}
    </form>
  )
}

const keyOf = (e: unknown): string | undefined => (e as { error?: { key?: string } } | null)?.error?.key

/** 볼 수 없는 저장소면 GitHub 계정을 연결하러 가는 길을 함께 보인다 */
function SourceError({ text, code }: { text: string; code: string | undefined }) {
  const t = useT()
  return (
    <div className="flex flex-col items-start gap-2">
      <ErrorLine>{text}</ErrorLine>
      {code === NO_ACCESS ? (
        <Button size="sm" onClick={() => go(CONNECTIONS)}>
          {t('plugins.source_connect')}
        </Button>
      ) : null}
    </div>
  )
}

function SourceRow({ source: s, entries, actions, onChanged }: { source: PluginSource; entries: Entry[]; actions: Actions; onChanged: () => void }) {
  const t = useT()
  const [removing, setRemoving] = React.useState(false)
  const remove = async () => {
    if ((await act('plugins.remove_source', { repo: s.repo })) !== undefined) onChanged()
  }
  const facts = [s.branch ? t('plugins.source_branch', { branch: s.branch }) : null, t('plugins.source_count', { n: entries.length })]
  return (
    <SettingsRow
      data-source={s.repo}
      label={<RepoName repo={s.repo} badge={s.private ? t('plugins.source_private') : null} />}
      hint={facts.filter(Boolean).join(' · ')}
      below={
        <>
          {s.error ? <SourceError text={rpcErrorText(s.error)} code={s.error.key} /> : null}
          {s.problems.map((p) => (
            <ErrorLine key={p.path}>{t('plugins.source_problem', { path: p.path, reason: p.reason })}</ErrorLine>
          ))}
          {entries.length ? (
            <div className="max-h-80 divide-y divide-line overflow-y-auto rounded-md border border-line">
              {entries.map((e) => (
                <ListRow
                  key={e.key}
                  data-plugin={e.key}
                  title={e.name}
                  subtitle={e.description || undefined}
                  meta={<span className="tabular-nums">{e.installed?.version ?? e.catalog?.latest}</span>}
                  actions={e.installed ? <Badge>{t('plugins.source_installed')}</Badge> : <InstallButton size="sm" entry={e} actions={actions} label={t('plugins.install')} />}
                  onClick={() => go({ screen: 'plugins', key: e.key })}
                />
              ))}
            </div>
          ) : null}
          <AlertDialog
            open={removing}
            onOpenChange={setRemoving}
            title={t('plugins.source_remove_title', { repo: s.repo })}
            description={t('plugins.source_remove_description')}
            confirmLabel={t('plugins.source_remove')}
            cancelLabel={t('common.cancel')}
            onConfirm={() => void remove()}
          />
        </>
      }
    >
      <IconButton label={t('plugins.source_remove_of', { repo: s.repo })} onClick={() => setRemoving(true)}>
        <Trash2 />
      </IconButton>
    </SettingsRow>
  )
}

function FromFile({ actions }: { actions: Actions }) {
  const t = useT()
  const [path, setPath] = React.useState('')
  const busy = actions.busy === FILE_BUSY
  const from = async (pick: () => Promise<string | null>) => {
    const p = await pick()
    if (p) void actions.installFile(p)
  }
  return (
    <SettingsSection title={t('plugins.file')}>
      <SettingsRow
        label={t('plugins.file_label')}
        hint={t('plugins.file_hint')}
        data-testid="plugin-from-file"
        below={
          inTauri ? undefined : (
            <form
              className="flex items-center gap-2"
              onSubmit={(e) => {
                e.preventDefault()
                if (path.trim()) void actions.installFile(path.trim())
              }}
            >
              <Input className="min-w-0 flex-1 font-mono" aria-label={t('plugins.file_path')} placeholder={t('plugins.file_path')} value={path} spellCheck={false} onChange={(e) => setPath(e.target.value)} />
              <Button type="submit" disabled={!path.trim() || busy} aria-busy={busy || undefined}>
                {busy ? <Installing /> : t('plugins.install')}
              </Button>
            </form>
          )
        }
      >
        {inTauri ? (
          busy ? (
            <Button disabled aria-busy>
              <Installing />
            </Button>
          ) : (
            <>
              <Button onClick={() => void from(pickArchive)}>
                <FileArchive />
                {t('plugins.file_pick')}
              </Button>
              <Button onClick={() => void from(pickFolder)}>
                <FolderOpen />
                {t('plugins.folder_pick')}
              </Button>
            </>
          )
        ) : null}
      </SettingsRow>
    </SettingsSection>
  )
}
