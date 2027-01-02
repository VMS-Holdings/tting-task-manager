// 요소가 스크롤 칸에 보이는지. `margin` 을 주면 그만큼 미리 보인 것으로 친다
import * as React from 'react'

export function useInView(ref: React.RefObject<HTMLElement | null>, { margin = '0px', threshold = 0 }: { margin?: string; threshold?: number } = {}): boolean {
  const [seen, setSeen] = React.useState(false)
  React.useEffect(() => {
    const el = ref.current
    if (!el) return
    // rootMargin 은 root 에만 붙는다. 창을 root 로 두면 스크롤 칸에서 잘려 미리 보지 못한다
    const root = el.closest('[data-radix-scroll-area-viewport]')
    const watch = new IntersectionObserver((all) => setSeen(all.at(-1)!.isIntersecting && all.at(-1)!.intersectionRatio >= threshold), { root, rootMargin: margin, threshold })
    watch.observe(el)
    return () => watch.disconnect()
  }, [ref, margin, threshold])
  return seen
}
