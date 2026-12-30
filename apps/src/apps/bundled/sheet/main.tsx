// 시트: CSV 파일을 표로 고친다. 고르고 있는 칸은 적힌 글(수식)을, 나머지는 계산한 값을 보인다.
import { Button, cn, ScrollArea } from '@tting-task-manager/ui'
import { Columns3, Rows3 } from 'lucide-react'
import * as React from 'react'
import { createRoot } from 'react-dom/client'
import '../shared/app.css'
import { FileApp } from '../shared/file'
import { tting } from '../shared/sdk'
import { calculator, colName, parseCsv, squared, toCsv } from './sheet'

const MAX_ROWS = 200
const MAX_COLS = 26
const HEAD = 'h-7 border border-line bg-hover px-2 text-meta font-medium text-ink2'
const isSheet = (name: string) => /\.csv$/i.test(name)

function Table({ text, setText }: { text: string; setText: (text: string) => void }) {
  const grid = React.useMemo(() => squared(parseCsv(text)), [text])
  const valueAt = React.useMemo(() => calculator(grid), [grid])
  const [at, setAt] = React.useState<{ r: number; c: number } | null>(null)
  const rows = grid.slice(0, MAX_ROWS)
  const cols = Math.min(grid[0]!.length, MAX_COLS)
  const put = (next: string[][]) => setText(toCsv(next))
  const edit = (r: number, c: number, v: string) => put(grid.map((row, y) => (y === r ? row.map((cell, x) => (x === c ? v : cell)) : row)))
  return (
    <>
      <div className="flex shrink-0 items-center gap-2 border-b border-line px-4 py-2">
        <span className="w-10 shrink-0 text-meta font-medium text-ink2 tabular-nums">{at ? colName(at.c) + (at.r + 1) : ''}</span>
        <span className="min-w-0 flex-1 truncate font-mono text-sub text-ink">{at ? (grid[at.r]?.[at.c] ?? '') : tting.t('hint')}</span>
        <Button size="sm" variant="ghost" onClick={() => put([...grid, grid[0]!.map(() => '')])}>
          <Rows3 />
          {tting.t('add_row')}
        </Button>
        <Button size="sm" variant="ghost" onClick={() => put(grid.map((row) => [...row, '']))}>
          <Columns3 />
          {tting.t('add_col')}
        </Button>
      </div>
      <ScrollArea className="min-h-0 flex-1">
        <table className="border-collapse">
          <thead>
            <tr>
              <th className={cn(HEAD, 'w-10')} />
              {Array.from({ length: cols }, (_, c) => (
                <th key={c} className={HEAD}>
                  {colName(c)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, r) => (
              <tr key={r}>
                <th className={cn(HEAD, 'tabular-nums')}>{r + 1}</th>
                {row.slice(0, cols).map((raw, c) => {
                  const here = at?.r === r && at.c === c
                  return (
                    <td key={c} className="border border-line p-0">
                      <input
                        aria-label={colName(c) + (r + 1)}
                        className={cn('h-7 w-28 bg-transparent px-2 text-sub text-ink outline-none focus:bg-accent-soft', raw.startsWith('=') && !here && 'font-medium')}
                        value={here ? raw : valueAt(r, c)}
                        onFocus={() => setAt({ r, c })}
                        onChange={(e) => edit(r, c, e.target.value)}
                      />
                    </td>
                  )
                })}
              </tr>
            ))}
          </tbody>
        </table>
        {grid.length > MAX_ROWS || grid[0]!.length > MAX_COLS ? <p className="p-4 text-sub text-ink2">{tting.t('more', { rows: MAX_ROWS, cols: MAX_COLS })}</p> : null}
      </ScrollArea>
    </>
  )
}

tting.ready(() =>
  createRoot(document.getElementById('root')!).render(<FileApp options={{ mine: isSheet, create: { suffix: '.csv' } }}>{(text, setText) => <Table text={text} setText={setText} />}</FileApp>),
)
