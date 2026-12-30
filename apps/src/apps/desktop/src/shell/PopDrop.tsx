// 떼어 낸 창을 끌어 heading 위에 두면 놓을 자리를 보이고, 놓으면 그 창이 앱 창으로 돌아온다 (macOS · Windows). 끄는 것은 데스크톱이 알린다.
import { cn } from '@tting-task-manager/ui'
import * as React from 'react'
import { useT } from '../i18n'
import { callBack, onPopOver } from './pop'

const covers = (r: DOMRect, [x, y]: [number, number]): boolean => {
  const at = { x: x * window.innerWidth, y: y * window.innerHeight }
  return at.x >= r.left && at.x < r.right && at.y >= r.top && at.y < r.bottom
}

export function PopDrop() {
  const t = useT()
  const heading = React.useRef<HTMLDivElement>(null)
  const [over, setOver] = React.useState(false)
  React.useEffect(
    () =>
      onPopOver((o) => {
        const here = !!o.at && !!heading.current && covers(heading.current.getBoundingClientRect(), o.at)
        setOver(here && !o.dropped)
        if (here && o.dropped) callBack(o.id)
      }),
    [],
  )
  return (
    <div ref={heading} data-testid="pop-drop" data-over={over ? '' : undefined} className="pointer-events-none absolute inset-0 z-30 p-1">
      <div className={cn('flex h-full items-center justify-end rounded-md border-2 border-dashed border-accent bg-accent-soft px-3 text-sub font-medium text-ink', !over && 'hidden')}>{t('chat.pop_drop')}</div>
    </div>
  )
}
