// 설정 → 플러그인: 저장소 등록 · 파일에서 설치와 받는 채널 · 자동 업데이트. 플러그인마다의 설정은 그 플러그인 상세에 있다.
import { Button } from '@tting-task-manager/ui'
import { useT } from '../../i18n'
import { go } from '../../shell/nav'
import { ReceiveRows } from '../plugins/PluginSettings'
import { PluginSources } from '../plugins/PluginSources'
import { SettingsPage, SettingsSection } from './parts'

export function PluginsPage() {
  const t = useT()
  return (
    <SettingsPage title={t('settings.menu.plugins')} description={t('settings.menu_desc.plugins')}>
      <PluginSources />
      <SettingsSection
        title={t('plugins.source_settings')}
        actions={
          <Button size="sm" variant="ghost" onClick={() => go({ screen: 'plugins' })}>
            {t('plugins.see_all')}
          </Button>
        }
      >
        <ReceiveRows />
      </SettingsSection>
    </SettingsPage>
  )
}
