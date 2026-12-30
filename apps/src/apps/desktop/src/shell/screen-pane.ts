// 플러그인 칸 하나에 화면을 묻고 대신 누르게 한다. 칸 안에서는 셸이 끼운 `__sdk/screen.js` 가 답한다.
// 물을 때마다 포트를 새로 준다: 어느 칸의 답인지 `MessageEvent.source` 로 가리지 않아도 된다 (post-message.ts).
import { postPort, postTo } from '../parts/post-message'

export type PaneAsk =
  | { op: 'read'; prefix: string; max: number; find?: string; settle?: boolean }
  | { op: 'label'; ref: string }
  | { op: 'act'; ref: string; action: string; value?: string }

const RETRY_MS = 400
/** 되물은 칸이 이만큼 답이 없으면 비서가 누른 것으로 본다 */
const HEARD_MS = 1_000

export class Pane {
  /** 비서가 이 칸에서 마지막으로 누른 것의 이름. 사람이 칸을 직접 만지면 비운다 */
  driven: string | null = null
  /** 비서가 마지막으로 누를 때 연 포트. 사람이 만졌다는 소식이 이리로 온다 */
  private line: MessagePort | null = null
  private touched = 0
  private checking = 0
  private asking = false
  /** 비서가 누른 뒤 사람이 확인 창에 한 답. 누르기가 끝나기 전에 답할 수도 있어 모아 둔다 */
  private reply: 'allowed' | 'refused' | null = null
  private cancel: (() => void) | null = null
  private wake: (() => void) | null = null

  constructor(
    readonly prefix: string,
    readonly frame: () => HTMLIFrameElement | null,
  ) {}

  /** 칸에 한 번 묻는다. 읽기는 칸 문서가 아직 뜨는 중이면 답할 때까지 다시 묻는다 */
  async ask(m: PaneAsk, ms: number): Promise<string> {
    const until = Date.now() + ms
    for (;;) {
      const left = until - Date.now()
      if (left <= 0) throw new Error('this plugin did not answer; it may still be loading')
      const got = await this.once(m, m.op === 'read' && !m.settle ? Math.min(left, RETRY_MS) : left)
      if (got !== null) return got
    }
  }

  private once(m: PaneAsk, ms: number): Promise<string | null> {
    const w = this.frame()?.contentWindow
    if (!w) return Promise.reject(new Error('this plugin is closed'))
    const { port1, port2 } = new MessageChannel()
    return new Promise((resolve, reject) => {
      const late = setTimeout(() => (port1.close(), resolve(null)), ms)
      port1.onmessage = (e) => {
        const r = (e.data ?? {}) as { kind?: string; at?: number; ok?: boolean; value?: { text?: string }; error?: string }
        if (r.kind === 'human' && this.line === port1) {
          this.touched = Number(r.at)
          this.driven = null
        }
        if (r.kind !== 'result') return
        clearTimeout(late)
        // 누르기의 포트는 열어 둔다. 사람이 만졌다는 소식이 뒤에 온다
        if (m.op !== 'act') port1.close()
        if (r.ok) resolve(String(r.value?.text ?? ''))
        else reject(new Error(r.error ?? 'failed'))
      }
      if (m.op === 'act') this.line = port1
      postTo(w, { kind: 'screen', ...m }, window, [port2])
    })
  }

  drive(label: string): void {
    this.driven = label
    this.reply = null
  }

  /**
   * 방금 온 요청이 비서가 눌러서 나온 것이면 그 이름. 요청과 「사람이 만졌다」는 다른 포트로 와서 소식이 늦을 수 있다.
   * 소식이 오는 포트로 되물으면 답보다 먼저 보낸 소식은 다 들은 것이다. 요청이 온 뒤에 만진 것은 치지 않는다
   */
  async driver(): Promise<string | null> {
    const { driven, line } = this
    if (driven === null || !line) return driven
    const came = Date.now()
    this.checking++
    await new Promise<void>((resolve) => {
      const id = crypto.randomUUID()
      const heard = (e: MessageEvent) => {
        if (e.data?.kind === 'heard' && e.data.id === id) done()
      }
      const done = () => {
        clearTimeout(late)
        line.removeEventListener('message', heard)
        resolve()
      }
      const late = setTimeout(done, HEARD_MS)
      line.addEventListener('message', heard)
      postPort(line, { kind: 'heard', id })
    })
    this.checking--
    this.wake?.()
    return this.driven === null && this.touched <= came ? null : driven
  }

  confirming(cancel: (() => void) | null): void {
    this.asking = cancel !== null
    this.cancel = cancel
    this.wake?.()
  }

  answered(ok: boolean): void {
    this.reply = ok && this.reply !== 'refused' ? 'allowed' : 'refused'
  }

  /** 확인 창이 모두 닫힐 때까지 기다려 사람의 답을 준다. 묻지 않았으면 null */
  async person(ms: number): Promise<'allowed' | 'refused' | null> {
    const until = Date.now() + ms
    while (this.asking || this.checking > 0) {
      const late = await new Promise<boolean>((resolve) => {
        const timer = setTimeout(() => resolve(true), Math.max(0, until - Date.now()))
        this.wake = () => (clearTimeout(timer), resolve(false))
      })
      this.wake = null
      if (late) {
        this.cancel?.()
        throw new Error('the user did not answer the confirmation in time, so it did not run')
      }
      // 이어서 묻는 확인 창이 뜰 틈
      await new Promise((r) => setTimeout(r, 50))
    }
    return this.reply
  }
}

const panes = new Set<Pane>()
let last = 0

const letters = (n: number): string => (n < 26 ? '' : letters(Math.floor(n / 26) - 1)) + String.fromCharCode(97 + (n % 26))

export function openPane(frame: () => HTMLIFrameElement | null): Pane {
  return new Pane(letters(last++), frame)
}

export function keepPane(p: Pane): () => void {
  panes.add(p)
  return () => {
    panes.delete(p)
    p.confirming(null)
    p.answered(false)
  }
}

export const paneOfFrame = (el: HTMLIFrameElement): Pane | undefined => [...panes].find((p) => p.frame() === el)

export const paneOfRef = (ref: string): Pane | undefined => {
  const prefix = /^([a-z]+)\d+$/.exec(ref)?.[1]
  return [...panes].find((p) => p.prefix === prefix)
}
