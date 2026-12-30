// 토스트가 글 쓰는 칸을 가리지 않게, 토스트 자리에 걸리는 입력의 윗변 높이를 `--float-top` 으로 알린다 (@tting-task-manager/ui Toaster)
import * as React from 'react'

/** 토스트가 뜨는 자리: 창 오른쪽 아래 (둘레 24px 까지) */
const TOAST_WIDTH = 384
const TOAST_HEIGHT = 120

const inputs = new Set<HTMLElement>()

function tell(): void {
  const { innerWidth, innerHeight } = window
  const under = [...inputs].map((el) => el.getBoundingClientRect()).filter((r) => r.width > 0 && r.right > innerWidth - TOAST_WIDTH && r.bottom > innerHeight - TOAST_HEIGHT)
  const root = document.documentElement.style
  if (under.length) root.setProperty('--float-top', `${Math.round(Math.max(...under.map((r) => innerHeight - r.top)))}px`)
  else root.removeProperty('--float-top')
}

/** 이 입력 위로 토스트를 올린다. 가려진 화면의 입력은 크기가 0 이라 치지 않는다 */
export function useToastsAbove(ref: React.RefObject<HTMLElement | null>, shown = true): void {
  React.useEffect(() => {
    const el = ref.current
    if (!el) return
    inputs.add(el)
    const ro = new ResizeObserver(tell)
    ro.observe(el)
    window.addEventListener('resize', tell)
    return () => {
      inputs.delete(el)
      ro.disconnect()
      window.removeEventListener('resize', tell)
      tell()
    }
  }, [ref, shown])
}
