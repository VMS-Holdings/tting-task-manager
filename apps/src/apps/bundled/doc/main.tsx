// 문서: 마크다운 파일을 왼쪽에서 쓰고 오른쪽에서 꾸며진 모습으로 본다.
import { Markdown, ScrollArea } from '@tting-task-manager/ui'
import { createRoot } from 'react-dom/client'
import '../shared/app.css'
import { FileApp } from '../shared/file'
import { tting } from '../shared/sdk'

const EDITOR = 'block size-full resize-none bg-transparent p-4 font-mono text-sub leading-relaxed text-ink outline-none'
const isDoc = (name: string) => /\.(md|markdown)$/i.test(name) && !/\.slides\.md$/i.test(name)

function Doc() {
  return (
    <FileApp options={{ mine: isDoc, create: { suffix: '.md', template: tting.t('template') } }}>
      {(text, setText) => (
        <div className="grid min-h-0 flex-1 grid-cols-2">
          <textarea aria-label={tting.t('write')} spellCheck={false} className={EDITOR} value={text} onChange={(e) => setText(e.target.value)} />
          <ScrollArea className="min-h-0 border-l border-line">
            <div className="p-6">
              <Markdown>{text}</Markdown>
            </div>
          </ScrollArea>
        </div>
      )}
    </FileApp>
  )
}

tting.ready(() => createRoot(document.getElementById('root')!).render(<Doc />))
