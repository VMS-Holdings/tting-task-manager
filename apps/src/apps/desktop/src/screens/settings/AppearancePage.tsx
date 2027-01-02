import { Select, Switch } from '@tting-task-manager/ui'
import { LANG_NAMES, type Lang } from '@tting-task-manager/i18n'
import { setLang, useT } from '../../i18n'
import { appOf, OPTIONAL, turnedOff } from '../../shell/apps'
import { ScreenTile } from '../../shell/AppTile'
import { setTheme } from '../../shell/theme'
import { ZOOM_STEPS, zoomPct } from '../../shell/zoom'
import { setZoom, useZoom } from '../../shell/zoom-app'
import { SettingsPage, SettingsRow, SettingsSection } from './parts'
import { useSetter } from './useSettings'

export function AppearancePage() {
  const t = useT()
  const { data, busy, set } = useSetter()
  const zoom = useZoom()
  if (!data) return null
  const off = turnedOff(data.screens.off)
  return (
    <SettingsPage title={t('settings.menu.appearance')} description={t('settings.appearance.description')}>
      <SettingsSection>
        <SettingsRow label={t('settings.appearance.theme')} hint={t('settings.appearance.theme_hint')}>
          <Select
            className="w-40"
            aria-label={t('settings.appearance.theme')}
            value={data.theme}
            onValueChange={(v) => {
              setTheme(v as typeof data.theme)
              void set('theme', v)
            }}
            options={(['system', 'light', 'dark'] as const).map((v) => ({ value: v, label: t(`settings.theme.${v}`) }))}
          />
        </SettingsRow>
        <SettingsRow label={t('settings.appearance.language')} hint={t('settings.appearance.language_hint')}>
          <Select
            className="w-48"
            aria-label={t('settings.appearance.language')}
            value={data.language}
            onValueChange={(v) => {
              setLang(v)
              void set('language', v)
            }}
            options={data.languages.map((l) => ({ value: l, label: LANG_NAMES[l as Lang] ?? l }))}
          />
        </SettingsRow>
        <SettingsRow label={t('settings.appearance.zoom')} hint={t('settings.appearance.zoom_hint')}>
          <Select
            className="w-28"
            aria-label={t('settings.appearance.zoom')}
            value={String(zoom)}
            onValueChange={(v) => setZoom(Number(v))}
            options={[...new Set<number>([...ZOOM_STEPS, zoom])].sort((a, b) => a - b).map((z) => ({ value: String(z), label: `${zoomPct(z)}%` }))}
          />
        </SettingsRow>
      </SettingsSection>
      <SettingsSection title={t('settings.appearance.sidebar')} description={t('settings.appearance.sidebar_hint')}>
        {OPTIONAL.map((id) => (
          <SettingsRow key={id} leading={<ScreenTile id={id} />} label={t(appOf(id).label)}>
            <Switch
              checked={!off.includes(id)}
              disabled={busy}
              onCheckedChange={(on) => void set('screens.off', on ? off.filter((x) => x !== id) : [...off, id])}
              aria-label={t(appOf(id).label)}
              data-testid={`screen-${id}`}
            />
          </SettingsRow>
        ))}
      </SettingsSection>
    </SettingsPage>
  )
}
