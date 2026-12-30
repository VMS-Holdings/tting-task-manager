// 셸이 앱 출처마다 내는 SDK(`/__sdk/app.js`, 화면 파일이 먼저 싣는다)의 타입.
export interface AppRoute {
  /** 파일 연결로 열렸으면 내준 폴더와 그 아래 파일 */
  file?: { root: string; path: string }
}

export interface FileRef {
  root: string
  path: string
}

/** 연 글 파일. `text` 는 파일의 글, `now` 는 열 때 보일 글. 파일이 없어졌으면 `modified_ms` 가 null 이다 */
export interface Doc extends FileRef {
  text: string
  now: string
  modified_ms: number | null
  from_ms: number
  eol: string
  bom: boolean
}

interface Sdk {
  ready(f: () => void): void
  call<T = unknown>(method: string, args?: Record<string, unknown>): Promise<T>
  onRoute(f: (route: AppRoute | null) => void): () => void
  onFile(f: (file: FileRef | null) => void): () => void
  files: {
    open(file: FileRef): Promise<Doc>
    dirty(doc: Doc, now: string): boolean
    stale(doc: Doc, now: string): boolean
    keep(doc: Doc, now: string): boolean
    forget(file: FileRef): boolean
    unsaved(): FileRef[]
    save(doc: Doc, now: string): Promise<Doc>
  }
  t(key: string, vars?: Record<string, string | number>): string
  /** AI 에게 일을 맡긴다: 할 일을 하나 만든다 (`tasks:write` 가 있어야 한다) */
  delegate(text: string, file?: FileRef): Promise<{ ref: string; title: string }>
}

declare global {
  interface Window {
    tting: Sdk
  }
}

export const tting: Sdk = window.tting
