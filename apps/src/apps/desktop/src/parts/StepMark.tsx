// 온보딩 줄의 번호. 끝나면 체크로 바뀐다.
import { cn } from '@tting-task-manager/ui'
import { Check } from 'lucide-react'

export function StepMark({ n, done }: { n: number; done: boolean }) {
  return (
    <span aria-hidden className={cn('flex size-6 shrink-0 items-center justify-center rounded-full border border-input text-meta tabular-nums text-ink2 [&_svg]:size-3.5', done && 'bg-muted')}>
      {done ? <Check /> : n}
    </span>
  )
}
