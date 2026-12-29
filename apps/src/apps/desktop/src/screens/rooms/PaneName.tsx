// 같은 종류의 칸을 나란히 열었을 때의 칸 이름: 탭 줄 대신 제 이름만 적고, 바꿔 열 것은 이름 옆 메뉴에서 고른다
import { IconButton, Menu, MenuContent, MenuItem, MenuTrigger } from '@tting-task-manager/ui'
import { ChevronDown } from 'lucide-react'
import * as React from 'react'
import { useT } from '../../i18n'

export interface PaneSwap {
  key: string
  label: string
  icon?: React.ReactNode
  onSelect: () => void
}

export function PaneName({ name, swaps }: { name: string; swaps: PaneSwap[] }) {
  const t = useT()
  return (
    <div className="flex min-w-0 items-center gap-0.5">
      <h2 className="min-w-0 truncate text-sub font-semibold text-ink" title={name} data-testid="pane-name">
        {name}
      </h2>
      {swaps.length ? (
        <Menu>
          <MenuTrigger asChild>
            <IconButton size="sm" label={t('chat.pane_change')} noTooltip className="shrink-0" data-testid="pane-change">
              <ChevronDown />
            </IconButton>
          </MenuTrigger>
          <MenuContent align="start" className="max-w-pane-lg" onCloseAutoFocus={(e) => e.preventDefault()}>
            {swaps.map((s) => (
              <MenuItem key={s.key} onSelect={s.onSelect}>
                {s.icon}
                <span className="truncate">{s.label}</span>
              </MenuItem>
            ))}
          </MenuContent>
        </Menu>
      ) : null}
    </div>
  )
}
