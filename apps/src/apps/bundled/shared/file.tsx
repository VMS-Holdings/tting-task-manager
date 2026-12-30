// 파일 하나를 여는 앱의 공통 틀: 기본 폴더의 파일 목록, 새 파일, 열기, 저장, 바뀐 내용 표시.
// 읽기 · 저장 · 저장하지 않은 글 남기기는 SDK 의 `tting.files` 가 한다.
import { Button, EmptyState, ErrorLine, ScrollArea, SkeletonList } from '@tting-task-manager/ui'
import { FilePlus2, Files, RotateCcw, Save, Sparkles } from 'lucide-react'
import * as React from 'react'
import { type Doc, type FileRef, tting } from './sdk'

interface Entry {
  name: string
  kind: 'file' | 'dir'
}
interface Root {
  path: string
  builtin: boolean
}

export interface FileAppOptions {
  /** 이 앱이 목록에 보일 파일인가 */
  mine: (name: string) => boolean
  /** 새 파일의 이름 끝과 처음 넣는 글 */
  create: { suffix: string; template?: string }
}

const SAVED_MS = 1500
const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1)
const message = (e: unknown) => (e instanceof Error ? e.message : String(e))
const LINE = 'flex h-8 items-center gap-2 rounded-md px-2 text-left text-sub text-ink hover:bg-hover'
const desktop = async () => (await tting.call<{ items: Root[] }>('disk.roots')).items.find((r) => r.builtin)

function Home({ options, onOpen, onError }: { options: FileAppOptions; onOpen: (f: FileRef) => void; onError: (e: unknown) => void }) {
  const [state, setState] = React.useState<{ root: string; names: string[]; all: string[] } | null>(null)
  React.useEffect(() => {
    desktop()
      .then(async (desk) => {
        if (!desk) return setState({ root: '', names: [], all: [] })
        const items = (await tting.call<{ items: Entry[] }>('disk.list', { root: desk.path })).items
        setState({ root: desk.path, all: items.map((e) => e.name), names: items.filter((e) => e.kind === 'file' && options.mine(e.name)).map((e) => e.name) })
      })
      .catch(onError)
  }, [])
  const unsaved = React.useMemo(() => tting.files.unsaved(), [])
  const create = async () => {
    if (!state?.root) return
    const taken = new Set(state.all)
    const stem = tting.t('untitled')
    let name = stem + options.create.suffix
    for (let n = 2; taken.has(name); n++) name = `${stem} ${n}${options.create.suffix}`
    try {
      await tting.call('disk.create', { root: state.root, name, kind: 'file' })
      // 같은 이름의 파일에 남아 있던 글을 새 파일에 이어 쓰지 않는다
      tting.files.forget({ root: state.root, path: name })
      if (options.create.template) await tting.call('disk.write', { root: state.root, path: name, text: options.create.template })
      onOpen({ root: state.root, path: name })
    } catch (e) {
      onError(e)
    }
  }
  const add = (
    <Button onClick={() => void create()}>
      <FilePlus2 />
      {tting.t('new_file')}
    </Button>
  )
  if (!state) return <SkeletonList className="p-4" rows={4} />
  if (!state.names.length && !unsaved.length) return <EmptyState className="h-full" icon={<FilePlus2 />} title={tting.t('home_title')} description={tting.t('home_desc')} action={add} />
  return (
    <ScrollArea className="min-h-0 flex-1">
      <div className="flex flex-col gap-1 p-4">
        {unsaved.length ? (
          <section className="flex flex-col gap-1 pb-4">
            <h2 className="px-2 pb-1 text-sub text-ink2">{tting.t('drafts')}</h2>
            {unsaved.map((f) => (
              <button key={`${f.root}/${f.path}`} type="button" className={LINE} onClick={() => onOpen(f)}>
                <span className="shrink-0">{nameOf(f.path)}</span>
                <span className="min-w-0 truncate text-meta text-ink2">{`${f.root}/${f.path}`}</span>
              </button>
            ))}
          </section>
        ) : null}
        <p className="px-2 pb-2 text-sub text-ink2">{tting.t('home_desc')}</p>
        {state.names.map((name) => (
          <button key={name} type="button" className={LINE} onClick={() => onOpen({ root: state.root, path: name })}>
            <span className="min-w-0 flex-1 truncate">{name}</span>
          </button>
        ))}
        <div className="pt-3">{add}</div>
      </div>
    </ScrollArea>
  )
}

/** `children` 은 연 파일의 글과 그것을 바꾸는 함수를 받아 본문을 그린다 */
export function FileApp({ options, children }: { options: FileAppOptions; children: (text: string, setText: (text: string) => void) => React.ReactNode }) {
  /** 연 파일과 화면의 글 */
  const [page, setPage] = React.useState<{ doc: Doc; now: string } | null>(null)
  const [noRoom, setNoRoom] = React.useState(false)
  const [error, setError] = React.useState<string | null>(null)
  const [justSaved, setJustSaved] = React.useState(false)
  /** AI 에게 맡길 말을 적는 중이면 그 글, 아니면 null */
  const [ask, setAsk] = React.useState<string | null>(null)
  const [asked, setAsked] = React.useState<string | null>(null)
  const fail = (e: unknown) => setError(message(e))

  /** 파일을 열 때마다 하나씩 는다. 늦게 온 답이 그사이 연 다른 파일을 덮지 않는다 */
  const turn = React.useRef(0)
  const saving = React.useRef(false)
  const open = React.useCallback((f: FileRef) => {
    const mine = ++turn.current
    setError(null)
    setJustSaved(false)
    setAsk(null)
    setAsked(null)
    tting.files.open(f).then(
      (doc) => mine === turn.current && setPage({ doc, now: doc.now }),
      (e) => mine === turn.current && fail(e),
    )
  }, [])
  React.useEffect(() => tting.onFile((f) => f && open(f)), [open])
  const close = () => {
    turn.current++
    setPage(null)
    setJustSaved(false)
    setError(null)
  }

  const file = page?.doc ?? null
  const dirty = page !== null && tting.files.dirty(page.doc, page.now)
  const edit = (now: string) => setPage((p) => p && { ...p, now })
  React.useEffect(() => {
    setNoRoom(page !== null && !tting.files.keep(page.doc, page.now))
  }, [page])
  const revert = () => {
    if (!page) return
    if (page.doc.modified_ms !== null) return edit(page.doc.text)
    tting.files.forget(page.doc)
    close()
  }
  const save = async () => {
    if (!page || !dirty || saving.current) return
    const mine = turn.current
    saving.current = true
    setError(null)
    try {
      const doc = await tting.files.save(page.doc, page.now)
      if (mine !== turn.current) return
      setPage((p) => p && { doc, now: p.now })
      setJustSaved(true)
      window.setTimeout(() => setJustSaved(false), SAVED_MS)
    } catch (e) {
      if (mine === turn.current) fail(e)
    } finally {
      saving.current = false
    }
  }
  const delegate = async () => {
    if (!file || !ask?.trim()) return
    setError(null)
    try {
      const made = await tting.delegate(ask.trim(), file)
      setAsked(made.title)
      setAsk(null)
    } catch (e) {
      fail(e)
    }
  }
  const onKey = (e: React.KeyboardEvent) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
      e.preventDefault()
      void save()
    }
  }

  const notice = !page ? null : noRoom ? 'no_room' : page.doc.modified_ms === null ? 'gone' : tting.files.stale(page.doc, page.now) ? 'stale' : null

  return (
    <div className="flex h-full flex-col bg-bg text-ink" onKeyDown={onKey}>
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <strong className="min-w-0 truncate text-body">{file ? nameOf(file.path) : tting.t('name')}</strong>
        {dirty ? <span className="shrink-0 text-sub text-accent">{tting.t('unsaved')}</span> : justSaved ? <span className="shrink-0 text-sub text-ink2">{tting.t('saved')}</span> : null}
        <span className="flex-1" />
        {file ? (
          <>
            <Button variant="ghost" onClick={close}>
              <Files />
              {tting.t('files')}
            </Button>
            <Button variant="ghost" onClick={() => setAsk((a) => (a === null ? '' : null))}>
              <Sparkles />
              {tting.t('ask')}
            </Button>
            {dirty ? (
              <Button variant="ghost" onClick={revert}>
                <RotateCcw />
                {tting.t('revert')}
              </Button>
            ) : null}
            <Button disabled={!dirty} onClick={() => void save()}>
              <Save />
              {tting.t('save')}
            </Button>
          </>
        ) : null}
      </header>
      {file && ask !== null ? (
        <form
          className="flex shrink-0 items-center gap-2 border-b border-line px-4 py-2"
          onSubmit={(e) => {
            e.preventDefault()
            void delegate()
          }}
        >
          <input autoFocus aria-label={tting.t('ask')} placeholder={tting.t('ask_hint')} className="h-8 min-w-0 flex-1 rounded-md border border-line bg-panel px-3 text-sub text-ink outline-none focus:border-accent" value={ask} onChange={(e) => setAsk(e.target.value)} />
          <Button type="submit" disabled={!ask.trim()}>
            {tting.t('ask')}
          </Button>
        </form>
      ) : asked ? (
        <p className="shrink-0 border-b border-line px-4 py-2 text-sub text-ink2">{tting.t('asked', { title: asked })}</p>
      ) : null}
      {notice ? (
        <p role="status" className="shrink-0 border-b border-line px-4 py-2 text-sub text-ink">
          {tting.t(notice)}
        </p>
      ) : null}
      {error ? <ErrorLine className="p-4">{error}</ErrorLine> : null}
      <main className="flex min-h-0 flex-1 flex-col">{page ? children(page.now, edit) : <Home options={options} onOpen={open} onError={fail} />}</main>
    </div>
  )
}
