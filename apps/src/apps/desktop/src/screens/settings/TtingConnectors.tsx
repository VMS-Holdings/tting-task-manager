// 설정 → 연결의 「tting 계정의 커넥터」: tting 클라우드가 쓰는 것이라 보기만 하고, 더하고 끊는 일은 tting 웹에서 한다.
import { Badge, Button, Dot, ErrorLine, SkeletonList } from '@tting-task-manager/ui'
import { ExternalLink } from 'lucide-react'
import { openUrl } from '../../api'
import type { TtingConnector, TtingStatus } from '../../api-types'
import { useT } from '../../i18n'
import { TtingSignIn } from '../../parts/login-wait'
import type { Latest } from '../../shell/data'
import { SettingsBlock, SettingsRow, SettingsSection } from './parts'

export function TtingConnectorsSection({ status, connectors: q }: { status: TtingStatus | undefined; connectors: Latest<{ items: TtingConnector[]; manage_url: string }> }) {
  const t = useT()
  if (!status) return null
  const url = q.data?.manage_url
  return (
    <SettingsSection
      title={t('settings.connections.tting')}
      description={t('settings.connections.tting_hint')}
      actions={
        status.signed_in && url ? (
          <Button size="sm" variant="secondary" onClick={() => void openUrl(url)}>
            <ExternalLink />
            {t('settings.connections.tting_manage')}
          </Button>
        ) : null
      }
    >
      {!status.signed_in ? (
        <SettingsRow hint={t('settings.connections.tting_signed_out')}>
          <TtingSignIn login={status.login} size="sm" variant="secondary" />
        </SettingsRow>
      ) : q.error && !q.data ? (
        <SettingsBlock>
          <ErrorLine onRetry={q.reload} retryLabel={t('common.retry')}>
            {q.error}
          </ErrorLine>
        </SettingsBlock>
      ) : !q.data ? (
        <SettingsBlock>
          <SkeletonList rows={1} />
        </SettingsBlock>
      ) : q.data.items.length === 0 ? (
        <SettingsRow hint={t('settings.connections.tting_none')} />
      ) : (
        q.data.items.flatMap((c) =>
          c.connections.map((x) => (
            <SettingsRow
              key={x.id}
              data-tting-connection={x.id}
              leading={<Dot tone={x.usable ? 'ok' : 'warn'} />}
              label={
                <span className="flex min-w-0 items-center gap-2">
                  <Badge tone="outline">{c.name}</Badge>
                  <span className="truncate font-medium">{x.alias}</span>
                </span>
              }
              hint={x.usable ? null : t(`settings.connections.tting_remedy_${x.remedy ?? 'contact_operator'}`)}
            >
              <span className="text-meta text-ink2">{t(`settings.connections.tting_scope_${x.scope}`)}</span>
            </SettingsRow>
          )),
        )
      )}
    </SettingsSection>
  )
}
