// 로그인이 만료된 CLI: 다시 로그인하는 띠. 로그인하면 서버가 멈춘 대화와 Run 을 이어 간다.
import { Banner, Button, Spinner } from '@tting-task-manager/ui'
import { useT } from '../i18n'
import { signInExpired } from '../parts/providers'
import { useCliReady } from './CliReady'
import type { CliId } from './clis'
import { act } from './data'

export function SignInAgain({ cli, onDismiss }: { cli: CliId; onDismiss?: () => void }) {
  const t = useT()
  const { clis, openSetup, reload } = useCliReady()
  const now = clis?.find((c) => c.id === cli)
  const signIn = () => {
    if (now && !now.can_login) return openSetup()
    void act('agents.login', { provider: cli, again: true }).then(reload)
  }
  const close = onDismiss ? { onDismiss, dismissLabel: t('common.close') } : {}
  return (
    <Banner
      tone="warn"
      {...close}
      title={signInExpired(cli)}
      actions={
        now?.waiting ? (
          <Button size="sm" variant="ghost" onClick={() => void act('agents.cancel_login', { provider: cli }).then(reload)}>
            {t('common.cancel')}
          </Button>
        ) : (
          <Button size="sm" onClick={signIn}>
            {t('shell.sign_in_again')}
          </Button>
        )
      }
    >
      {now?.waiting ? (
        <span className="inline-flex items-center gap-2">
          <Spinner label={t('shell.cli_login_waiting')} className="size-3.5" />
          <span aria-hidden>{t('shell.cli_login_waiting')}</span>
        </span>
      ) : (
        t('shell.sign_in_expired_body')
      )}
    </Banner>
  )
}
