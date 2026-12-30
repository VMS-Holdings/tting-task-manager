// 슬라이드: 마크다운 파일을 `---` 줄에서 장으로 나눠 한 장씩 쓰고 본다.
import { Button, cn, Markdown, ScrollArea } from '@tting-task-manager/ui'
import { Plus, Trash2 } from 'lucide-react'
import * as React from 'react'
import { createRoot } from 'react-dom/client'
import '../shared/app.css'
import { FileApp } from '../shared/file'
import { tting } from '../shared/sdk'
import { joinSlides, slideTitle, splitSlides } from './slides'

const EDITOR = 'block size-full resize-none bg-transparent p-4 font-mono text-sub leading-relaxed text-ink outline-none'
const isDeck = (name: string) => /\.slides\.md$/i.test(name)

function Deck({ text, setText }: { text: string; setText: (text: string) => void }) {
  const slides = React.useMemo(() => splitSlides(text), [text])
  const [at, setAt] = React.useState(0)
  const cur = Math.min(at, slides.length - 1)
  const put = (next: string[], to: number) => {
    setText(joinSlides(next))
    setAt(to)
  }
  return (
    <div className="flex min-h-0 flex-1">
      <aside className="flex w-48 shrink-0 flex-col border-r border-line">
        <ScrollArea className="min-h-0 flex-1">
          <div className="flex flex-col gap-1 p-2">
            {slides.map((s, i) => (
              <button
                key={i}
                type="button"
                aria-current={i === cur}
                className={cn('flex h-8 items-center gap-2 rounded-md px-2 text-left text-sub text-ink hover:bg-hover', i === cur && 'bg-selected')}
                onClick={() => setAt(i)}
              >
                <span className="w-5 shrink-0 text-ink2 tabular-nums">{i + 1}</span>
                <span className="min-w-0 flex-1 truncate">{slideTitle(s)}</span>
              </button>
            ))}
          </div>
        </ScrollArea>
        <div className="flex gap-1 border-t border-line p-2">
          <Button size="sm" variant="ghost" aria-label={tting.t('slide_add')} onClick={() => put([...slides.slice(0, cur + 1), tting.t('slide_new'), ...slides.slice(cur + 1)], cur + 1)}>
            <Plus />
          </Button>
          <Button size="sm" variant="ghost" aria-label={tting.t('slide_delete')} disabled={slides.length < 2} onClick={() => put(slides.filter((_, i) => i !== cur), Math.max(0, cur - 1))}>
            <Trash2 />
          </Button>
        </div>
      </aside>
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex min-h-0 flex-1 items-center justify-center overflow-hidden bg-hover p-6">
          <div className="aspect-video max-h-full w-full max-w-3xl overflow-hidden rounded-lg bg-panel p-8 shadow-pop ring-1 ring-line">
            <Markdown>{slides[cur] ?? ''}</Markdown>
          </div>
        </div>
        <div className="h-40 shrink-0 border-t border-line">
          <textarea aria-label={tting.t('write')} spellCheck={false} className={EDITOR} value={slides[cur] ?? ''} onChange={(e) => put(slides.map((s, i) => (i === cur ? e.target.value : s)), cur)} />
        </div>
      </div>
    </div>
  )
}

tting.ready(() =>
  createRoot(document.getElementById('root')!).render(
    <FileApp options={{ mine: isDeck, create: { suffix: '.slides.md', template: tting.t('template') } }}>{(text, setText) => <Deck text={text} setText={setText} />}</FileApp>,
  ),
)
