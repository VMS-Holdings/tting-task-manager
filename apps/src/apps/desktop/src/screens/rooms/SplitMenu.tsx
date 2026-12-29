// 칸 제목 줄의 「나누기」: 옆이나 아래에 무엇을 열지 고른다
import { Button, IconButton, Menu, MenuContent, MenuItem, MenuLabel, MenuSeparator, MenuTrigger, type PaneSide, Segmented } from '@tting-task-manager/ui'
import { AppWindow, Columns2, Rows2, X } from 'lucide-react'
import * as React from 'react'
import { useT } from '../../i18n'

export interface SplitChoice {
  key: string
  label: string
  icon?: React.ReactNode
  apart?: boolean
  onSelect: (side: PaneSide) => void
}

/** `onPop`: 이 칸을 새 창으로 떼어 낸다 */
export function SplitMenu({ side: roomy, choices, onPop }: { side: 'right' | 'bottom'; choices: SplitChoice[]; onPop?: () => void }) {
  const t = useT()
  const [side, setSide] = React.useState(roomy)
  return (
    <Menu onOpenChange={(o) => o && setSide(roomy)}>
      <MenuTrigger asChild>
        <Button size="sm" data-testid="pane-split" aria-label={t('chat.pane_split')}>
          <Columns2 />
          <span className="hidden @sm/pane:inline">{t('chat.pane_split')}</span>
        </Button>
      </MenuTrigger>
      {/* 닫으며 초점이 이 칸으로 돌아오면 새로 연 칸이 골라지지 않는다 */}
      <MenuContent className="max-w-pane-lg" onCloseAutoFocus={(e) => e.preventDefault()}>
        {choices.length ? (
          <>
            <div className="px-1.5 pt-1 pb-1.5">
              <Segmented
                aria-label={t('chat.pane_split')}
                value={side}
                onChange={setSide}
                options={[
                  { value: 'right', label: t('chat.pane_right'), icon: <Columns2 /> },
                  { value: 'bottom', label: t('chat.pane_below'), icon: <Rows2 /> },
                ]}
              />
            </div>
            <MenuLabel>{t('chat.pane_open')}</MenuLabel>
          </>
        ) : null}
        {choices.map((c) => (
          <React.Fragment key={c.key}>
            {c.apart ? <MenuSeparator /> : null}
            <MenuItem onSelect={() => c.onSelect(side)}>
              {c.icon}
              <span className="truncate">{c.label}</span>
            </MenuItem>
          </React.Fragment>
        ))}
        {onPop ? (
          <>
            {choices.length ? <MenuSeparator /> : null}
            <MenuItem onSelect={onPop} data-testid="pane-pop">
              <AppWindow />
              <span className="truncate">{t('chat.pane_pop')}</span>
            </MenuItem>
          </>
        ) : null}
      </MenuContent>
    </Menu>
  )
}

export function ClosePane({ onClose }: { onClose: () => void }) {
  const t = useT()
  return (
    <IconButton size="sm" label={t('chat.pane_close')} onClick={onClose} data-testid="pane-close">
      <X />
    </IconButton>
  )
}
