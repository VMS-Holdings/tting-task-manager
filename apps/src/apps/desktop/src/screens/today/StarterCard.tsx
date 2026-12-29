// 오늘 화면의 「비서 세팅」 안내. 다 켜거나 닫으면 사라진다 (`app.starter`).
import { Button, Card, IconButton } from '@tting-task-manager/ui'
import { X } from 'lucide-react'
import type { StarterState } from '../../api-types'
import { useT } from '../../i18n'
import { go } from '../../shell/nav'
import { starterProgress } from '../settings/starter'

export function StarterCard({ state, onClose }: { state: StarterState; onClose: () => void }) {
  const t = useT()
  const { done, total } = starterProgress(state)
  return (
    <Card data-testid="starter-card" className="flex max-w-page-read items-center gap-3 px-3 py-3">
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 text-sub font-semibold text-ink">
          {t('settings.menu.starter')}
          <span className="text-meta font-normal tabular-nums text-ink2">{t('shell.tour_progress', { n: done, total })}</span>
        </div>
        <div className="mt-0.5 text-meta text-ink2">{t('starter.card_hint')}</div>
      </div>
      <Button size="sm" onClick={() => go({ screen: 'settings', tab: 'starter' })}>
        {t('starter.card_go')}
      </Button>
      <IconButton size="sm" label={t('starter.card_close')} onClick={onClose}>
        <X />
      </IconButton>
    </Card>
  )
}
