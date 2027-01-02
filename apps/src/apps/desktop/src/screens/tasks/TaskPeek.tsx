// 보드 · 목록 옆에 연 할 일. 화면을 떠나지 않고 읽고 고치고 답한다. 주소의 `task` 가 연 것을 정한다
import { Button, IconButton, PaneHead } from '@tting-task-manager/ui'
import { ArrowUpRight, X } from 'lucide-react'
import * as React from 'react'
import { useT } from '../../i18n'
import { TaskRef } from '../../parts/task'
import { go, taskRoute } from '../../shell/nav'
import { TaskSide } from '../rooms/TaskSide'

const BUSY = 'input, textarea, select, [contenteditable="true"], [role="menu"], [role="dialog"], [role="listbox"]'

export function TaskPeek({ task, active, onClose }: { task: string; active: boolean; onClose: () => void }) {
  const t = useT()
  const close = React.useRef(onClose)
  close.current = onClose
  React.useEffect(() => {
    if (!active) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || document.activeElement?.closest(BUSY) || document.querySelector('[role="menu"], [role="dialog"], [role="alertdialog"]')) return
      close.current()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [active])
  return (
    <div data-testid="task-peek" className="flex h-full min-h-0 flex-col">
      <PaneHead
        leading={<TaskRef value={task} />}
        actions={
          <>
            <Button size="sm" variant="ghost" onClick={() => go(taskRoute(task))}>
              <ArrowUpRight />
              {t('tasks.peek_room')}
            </Button>
            <IconButton size="sm" label={t('common.close')} onClick={onClose}>
              <X />
            </IconButton>
          </>
        }
      />
      <div className="min-h-0 flex-1">
        <TaskSide key={task} task={task} active={active} headed />
      </div>
    </div>
  )
}
