// 차트 위젯: 기본 폴더의 CSV 를 막대로 그린다. 파일을 고치면 다음에 볼 때 따라 바뀐다.
import * as React from 'react'
import { createRoot } from 'react-dom/client'
import '../shared/app.css'
import { tting } from '../shared/sdk'
import { parseCsv } from './sheet'

/** 첫 실행 구성이 기본 폴더에 넣는 예시 자료. 첫 칸이 이름, 둘째 칸이 값이다 */
const CHART_FILE = 'sample-metrics.csv'
const BAR = 10
const CHART_H = 40
const REFRESH_MS = 15_000

interface Root {
  path: string
  builtin: boolean
}

function Chart() {
  const [text, setText] = React.useState<string | null>(null)
  const [missing, setMissing] = React.useState(false)
  React.useEffect(() => {
    const read = async () => {
      try {
        const desk = (await tting.call<{ items: Root[] }>('disk.roots')).items.find((r) => r.builtin)
        if (!desk) return setMissing(true)
        setText((await tting.call<{ text: string }>('disk.read', { root: desk.path, path: CHART_FILE })).text)
        setMissing(false)
      } catch {
        setMissing(true)
      }
    }
    void read()
    const id = window.setInterval(() => void read(), REFRESH_MS)
    return () => window.clearInterval(id)
  }, [])
  if (missing) return <p className="px-3 text-sub text-ink2">{tting.t('chart_missing', { name: CHART_FILE })}</p>
  if (text === null) return null
  const [head, ...body] = parseCsv(text)
  const rows = body.map((r) => ({ label: r[0] ?? '', n: Number(r[1]) })).filter((r) => r.label && Number.isFinite(r.n))
  const last = rows.at(-1)
  if (!last) return <p className="px-3 text-sub text-ink2">{tting.t('empty')}</p>
  const max = Math.max(1, ...rows.map((r) => r.n))
  return (
    <div className="flex size-full flex-col gap-1 px-3">
      <span className="flex items-baseline gap-2">
        <span className="text-title font-semibold text-ink tabular-nums">{last.n}</span>
        <span className="truncate text-meta text-ink2">{head?.[1]}</span>
      </span>
      <svg viewBox={`0 0 ${rows.length * BAR} ${CHART_H}`} preserveAspectRatio="none" className="min-h-0 w-full flex-1" role="img" aria-label={head?.[1]}>
        {rows.map((r, i) => {
          const h = Math.max(1, (r.n / max) * CHART_H)
          return (
            <rect key={r.label} x={i * BAR + 1} y={CHART_H - h} width={BAR - 2} height={h} rx={1} className="fill-accent">
              <title>{`${r.label} ${r.n}`}</title>
            </rect>
          )
        })}
      </svg>
      <span className="flex justify-between text-meta text-ink2">
        <span>{rows[0]!.label}</span>
        <span>{last.label}</span>
      </span>
    </div>
  )
}

tting.ready(() => {
  // 위젯 카드의 바탕이 비치게 한다
  document.documentElement.style.background = 'transparent'
  document.body.style.background = 'transparent'
  createRoot(document.getElementById('root')!).render(<Chart />)
})
