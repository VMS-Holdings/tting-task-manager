// 새 할 일을 어느 컴퓨터에서 할지 고르는 칸. 다른 컴퓨터가 없으면 보이지 않는다
import { Button, Menu, MenuContent, MenuLabel, MenuRadioGroup, MenuRadioItem, MenuTrigger } from '@tting-task-manager/ui'
import { ChevronDown, Monitor } from 'lucide-react'
import { useT } from '../i18n'
import { computerName, platformName, readComputers, REOPEN_MS, useComputers } from './computers'

const HERE = 'here'

export function RunOn({ value, onChange, withFiles }: { value: string | null; onChange: (computer: string | null) => void; /** 첨부가 있다: 다른 컴퓨터로 보낼 수 없다 */ withFiles: boolean }) {
  const t = useT()
  const { items } = useComputers()
  if (!items.length) return null
  const chosen = items.find((c) => c.id === value)
  const name = chosen ? computerName(chosen) : t('computers.this')
  return (
    <Menu onOpenChange={(open) => open && readComputers(REOPEN_MS)}>
      <MenuTrigger asChild>
        <Button size="sm" variant={chosen ? 'accent' : 'ghost'} aria-label={t('computers.run_on_is', { name })} data-testid="run-on">
          <Monitor />
          <span className="max-w-40 truncate">{name}</span>
          <ChevronDown />
        </Button>
      </MenuTrigger>
      <MenuContent align="start" side="top" className="max-w-pane-lg">
        <MenuLabel>{t('computers.run_on')}</MenuLabel>
        <MenuRadioGroup value={value ?? HERE} onValueChange={(v) => onChange(v === HERE ? null : v)}>
          <MenuRadioItem value={HERE}>{t('computers.this')}</MenuRadioItem>
          {items.map((c) => (
            <MenuRadioItem key={c.id} value={c.id} disabled={!c.online || withFiles} title={c.online ? undefined : t('computers.off_hint')}>
              <span className="min-w-0 flex-1 truncate">{[computerName(c), platformName(c.platform)].filter(Boolean).join(' · ')}</span>
              {c.online ? null : <span className="shrink-0 text-meta text-ink2">{t('computers.off')}</span>}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        <p className="max-w-64 px-2 py-1 text-meta text-ink2">{t(withFiles ? 'computers.no_files' : 'computers.run_on_hint')}</p>
      </MenuContent>
    </Menu>
  )
}
