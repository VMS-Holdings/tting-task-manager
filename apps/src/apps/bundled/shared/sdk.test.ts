// 셸이 앱마다 싣는 `bundled/_sdk/app.js` 의 글 파일 다루기를, 브라우저 없이 흉내 낸 셸에 대고 본다.
import { readFileSync } from 'node:fs'
import { beforeEach, describe, expect, it } from 'vitest'
import type { AppRoute, FileRef, tting } from './sdk'

const SOURCE = readFileSync(new URL('../../../../bundled/_sdk/app.js', import.meta.url), 'utf8')
const FILE: FileRef = { root: '/work', path: 'notes/a.txt' }

/** 디스크에 있는 파일 */
let disk: Map<string, { text: string; ms: number }>
let store: Map<string, string>
let full: boolean
let clock: number

const RPC: Record<string, (a: Record<string, any>) => unknown> = {
  'disk.read': ({ path }) => {
    const f = disk.get(path)
    if (!f) throw new Error('missing')
    return { text: f.text, modified_ms: f.ms }
  },
  'disk.create': ({ dir, name }) => {
    const path = dir ? `${dir}/${name}` : name
    if (disk.has(path)) throw new Error('exists')
    disk.set(path, { text: '', ms: ++clock })
  },
  'disk.write': ({ path, text, expect_ms }) => {
    const f = disk.get(path)
    if (!f) throw new Error('missing')
    if (expect_ms === undefined ? f.text : expect_ms !== f.ms) throw new Error('conflict')
    disk.set(path, { text, ms: ++clock })
    return { modified_ms: clock }
  },
}

function boot(nested = false) {
  let hear: (e: unknown) => void = () => {}
  const reply = (data: unknown) => hear({ source: parent, data })
  const parent: Record<string, unknown> = {
    postMessage: (m: { kind: string; seq: number; method: string; args: Record<string, unknown> }) => {
      if (m.kind !== 'host') return
      queueMicrotask(() => {
        try {
          reply({ kind: 'result', seq: m.seq, ok: true, value: RPC[m.method]!(m.args) })
        } catch (e) {
          reply({ kind: 'result', seq: m.seq, ok: false, error: { message: (e as Error).message } })
        }
      })
    },
  }
  const win: Record<string, any> = { parent, top: nested ? {} : parent, addEventListener: (_: string, f: typeof hear) => (hear = f) }
  // `Object.keys(localStorage)` 가 저장한 키를 주는 것까지 흉내 낸다
  const localStorage = new Proxy({} as Record<string, unknown>, {
    get: (_, k) =>
      ({
        getItem: (key: string) => store.get(key) ?? null,
        removeItem: (key: string) => void store.delete(key),
        setItem: (key: string, v: string) => {
          if (full) throw new Error('QuotaExceededError')
          store.set(key, v)
        },
      })[k as string],
    ownKeys: () => [...store.keys()],
    getOwnPropertyDescriptor: (_, k) => ({ value: store.get(k as string), enumerable: true, configurable: true }),
  })
  const document = { createElement: () => ({}), head: { prepend() {} }, documentElement: { dataset: {} } }
  new Function('window', 'document', 'localStorage', SOURCE)(win, document, localStorage)
  // 브라우저에서는 `window.tting` 이 곧 전역 `tting` 이다
  Object.assign(globalThis, { tting: win.tting })
  const route = (r: AppRoute & { seq?: number }) => reply({ kind: 'route', route: r })
  return { sdk: win.tting as typeof tting, reply, route }
}

beforeEach(() => {
  disk = new Map([[FILE.path, { text: 'one\ntwo\n', ms: 10 }]])
  store = new Map()
  full = false
  clock = 100
})

describe('tting.files', () => {
  it('CRLF 와 BOM 이 있는 파일은 열기만 해서는 바뀐 것이 없고, 저장하면 그대로 되돌린다', async () => {
    disk.set(FILE.path, { text: '\uFEFFone\r\ntwo\r\n', ms: 10 })
    const { sdk } = boot()
    const doc = await sdk.files.open(FILE)
    expect(doc.now).toBe('one\ntwo\n')
    expect(sdk.files.dirty(doc, doc.now)).toBe(false)
    await sdk.files.save(doc, 'one\nTWO\n')
    expect(disk.get(FILE.path)!.text).toBe('\uFEFFone\r\nTWO\r\n')
  })

  it('저장하지 않은 글은 다시 열면 이어지고, 그사이 파일이 바뀌었으면 알린다', async () => {
    const { sdk } = boot()
    sdk.files.keep(await sdk.files.open(FILE), 'mine')
    expect(sdk.files.unsaved()).toEqual([FILE])
    disk.set(FILE.path, { text: 'theirs', ms: 20 })
    const doc = await boot().sdk.files.open(FILE)
    expect(doc).toMatchObject({ text: 'theirs', now: 'mine', from_ms: 10, modified_ms: 20 })
    expect(sdk.files.stale(doc, doc.now)).toBe(true)
    sdk.files.keep(doc, doc.text)
    expect(sdk.files.unsaved()).toEqual([])
  })

  it('없어진 파일은 남은 글로 열고, 저장하면 같은 자리에 다시 만든다', async () => {
    const { sdk } = boot()
    sdk.files.keep(await sdk.files.open(FILE), 'mine')
    disk.clear()
    const doc = await sdk.files.open(FILE)
    expect(doc).toMatchObject({ now: 'mine', modified_ms: null })
    const saved = await sdk.files.save(doc, doc.now)
    expect(disk.get(FILE.path)!.text).toBe('mine')
    expect(sdk.files.dirty(saved, saved.now)).toBe(false)
    expect(sdk.files.unsaved()).toEqual([])
    disk.clear()
    await expect(sdk.files.open(FILE)).rejects.toThrow('missing')
  })

  it('연 뒤에 바뀐 파일은 덮어쓰지 않고, 글을 남길 자리가 없으면 false 를 준다', async () => {
    const { sdk } = boot()
    const doc = await sdk.files.open(FILE)
    disk.set(FILE.path, { text: 'theirs', ms: 20 })
    await expect(sdk.files.save(doc, 'mine')).rejects.toThrow('conflict')
    expect(disk.get(FILE.path)!.text).toBe('theirs')
    full = true
    expect(sdk.files.keep(doc, 'mine')).toBe(false)
  })
})

describe('tting.onFile', () => {
  it('같은 파일도 다시 열면 부르고, 언어가 바뀐 것뿐이면 부르지 않는다', () => {
    const { sdk, reply, route } = boot()
    const seen: (string | null)[] = []
    sdk.onFile((f) => seen.push(f?.path ?? null))
    reply({ kind: 'init', route: { file: FILE, seq: 1 } })
    reply({ kind: 'init', route: { file: FILE, seq: 1 } })
    route({ file: FILE, seq: 2 })
    route({})
    expect(seen).toEqual([FILE.path, FILE.path, null])
  })

  it('다른 플러그인이 끼워 넣은 칸에서는 셸의 말을 듣지 않는다', () => {
    const { sdk, reply } = boot(true)
    let seen = 0
    sdk.onFile(() => seen++)
    reply({ kind: 'init', route: { file: FILE, seq: 1 } })
    expect(seen).toBe(0)
  })
})
