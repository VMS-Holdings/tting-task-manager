// tting-task-manager 앱 SDK. 앱 화면이 `<script src="__sdk/app.js"></script>` 로 싣는다 (셸이 앱마다 같은 파일을 낸다).
// 셸과 인사하고(ready → init) 색 토큰 · 테마 · 언어를 입힌 뒤, 앱이 셸에 묻고(call) 자리가 바뀌는 것을 듣게(onRoute) 한다.
;(() => {
  const waiting = new Map()
  const routeListeners = new Set()
  const readyListeners = new Set()
  let seq = 0
  let init = null
  let route = null

  const style = document.createElement('style')
  document.head.prepend(style)

  const post = (msg) => window.parent.postMessage(msg, '*')
  const BOM = '\uFEFF'
  const DRAFT = 'draft:'
  const draftKey = (file) => `${DRAFT}${file.root}/${file.path}`

  /** 저장하지 않은 글 `{ root, path, text, modified_ms }`. `modified_ms` 는 그 글을 고치기 시작한 파일의 시각 */
  const drafts = {
    get(file) {
      try {
        return JSON.parse(localStorage.getItem(draftKey(file)))
      } catch {
        return null
      }
    },
    /** 남겼으면 true. 자리가 없으면 false 이고, 열려 있는 글은 그대로다 */
    set(file, draft) {
      try {
        if (draft) localStorage.setItem(draftKey(file), JSON.stringify({ root: file.root, path: file.path, ...draft }))
        else localStorage.removeItem(draftKey(file))
        return true
      } catch {
        return false
      }
    },
    all() {
      try {
        const keys = Object.keys(localStorage).filter((k) => k.startsWith(DRAFT))
        return keys.sort().map((k) => JSON.parse(localStorage.getItem(k)))
      } catch {
        return []
      }
    },
  }

  function dress(m) {
    if (typeof m.tokens_css === 'string') style.textContent = m.tokens_css
    if (typeof m.theme === 'string') document.documentElement.dataset.theme = m.theme
    if (typeof m.lang === 'string') document.documentElement.lang = m.lang
  }

  function setRoute(next) {
    route = next ?? null
    routeListeners.forEach((f) => f(route))
  }

  window.addEventListener('message', (e) => {
    // 다른 플러그인이 이 앱을 제 화면에 끼워 넣고 셸인 척하면 듣지 않는다
    if (e.source !== window.parent || window.parent !== window.top) return
    const m = e.data ?? {}
    if (m.kind === 'init') {
      dress(m)
      init = m
      route = m.route ?? null
      readyListeners.forEach((f) => f(m))
      readyListeners.clear()
      routeListeners.forEach((f) => f(route))
    } else if (m.kind === 'theme') dress(m)
    else if (m.kind === 'route') setRoute(m.route)
    else if (m.kind === 'result') {
      const w = waiting.get(m.seq)
      if (!w) return
      waiting.delete(m.seq)
      if (m.ok) w.resolve(m.value)
      else w.reject(Object.assign(new Error(m.error?.message ?? 'failed'), { code: m.error?.code }))
    }
  })

  window.tting = {
    /** 셸과 인사를 마치면 부른다. 이미 마쳤으면 바로 부른다 */
    ready(f) {
      if (init) f(init)
      else readyListeners.add(f)
    },
    /** manifest 의 `permissions.app` 에 적은 범위의 앱 RPC 를 부른다 */
    call(method, args = {}) {
      return new Promise((resolve, reject) => {
        waiting.set(++seq, { resolve, reject })
        post({ kind: 'host', seq, method, args })
      })
    },
    /** 창의 자리가 바뀔 때마다 부른다. 파일 연결로 열렸으면 `route.file` 에 `{ root, path }` 가 온다 */
    onRoute(f) {
      routeListeners.add(f)
      if (init) f(route)
      return () => routeListeners.delete(f)
    },
    get route() {
      return route
    },
    /** AI 에게 일을 맡긴다: 할 일을 하나 만든다 (manifest 에 `tasks:write` 가 있어야 한다). `file` 을 주면 그 파일의 자리를 본문에 적는다 */
    delegate(text, file) {
      const body = file ? `${text}\n\nFile: ${file.root}/${file.path}` : text
      return this.call('app.capture', { kind: 'task', title: text, body, text: body })
    },
    /** 파일이 새로 열릴 때마다 부른다. 같은 파일을 다시 열어도 부르고, 언어가 바뀐 것뿐이면 부르지 않는다. 파일 없이 열리면 null */
    onFile(f) {
      let last
      return this.onRoute((r) => {
        const key = r?.file ? JSON.stringify([r.file.root, r.file.path, r.seq]) : null
        if (key === last) return
        last = key
        f(r?.file ?? null)
      })
    },
    /**
     * 글 파일 하나를 열고 고치고 저장한다. 저장하지 않은 글은 다른 파일을 열거나 칸이 다시 떠도 남는다.
     * 화면의 글상자는 줄 끝을 LF 로만 돌려주므로 CRLF 와 BOM 은 여기서 떼고, 쓸 때 되돌린다.
     */
    files: {
      /** `text` 는 파일의 글, `now` 는 화면에 보일 글(저장하지 않은 글이 있으면 그 글). 파일을 못 읽어도 남은 글이 있으면 그 글로 열고, 이때 `modified_ms` 는 null 이다 */
      async open({ root, path }) {
        const file = { root, path }
        let r
        try {
          r = await tting.call('disk.read', file)
        } catch (e) {
          const kept = drafts.get(file)
          if (!kept) throw e
          return { ...file, text: '', now: kept.text, modified_ms: null, from_ms: kept.modified_ms, eol: '\n', bom: false }
        }
        const bom = r.text.startsWith(BOM)
        const eol = /\r\n?|\n/.exec(r.text)?.[0] ?? '\n'
        const text = r.text.slice(bom ? 1 : 0).replace(/\r\n?/g, '\n')
        const kept = drafts.get(file)
        const now = kept?.text ?? text
        return { ...file, text, now, modified_ms: r.modified_ms, from_ms: now === text ? r.modified_ms : kept.modified_ms, eol, bom }
      },
      /** 저장할 것이 있는가 */
      dirty: (doc, now) => doc.modified_ms === null || now !== doc.text,
      /** 저장하지 않은 글을 고치기 시작한 뒤로 파일이 바뀌었는가 */
      stale: (doc, now) => doc.modified_ms !== null && now !== doc.text && doc.from_ms !== doc.modified_ms,
      /** 고친 글을 남기거나, 고친 것이 없으면 지운다. 남기지 못했으면 false */
      keep: (doc, now) => drafts.set(doc, tting.files.dirty(doc, now) ? { text: now, modified_ms: doc.from_ms } : null),
      forget: (file) => drafts.set(file, null),
      /** 저장하지 않은 글이 있는 파일들. 이름이 바뀌거나 지워진 파일도 나온다 */
      unsaved: () => drafts.all().map(({ root, path }) => ({ root, path })),
      /** 연 뒤에 바뀐 파일이면 쓰지 않고 실패한다. 없어진 파일은 같은 자리에 새로 만든다. 새 `doc` 을 돌려준다 */
      async save(doc, now) {
        const { root, path } = doc
        const cut = path.lastIndexOf('/')
        if (doc.modified_ms === null) await tting.call('disk.create', { root, dir: path.slice(0, Math.max(cut, 0)), name: path.slice(cut + 1), kind: 'file' })
        const text = (doc.bom ? BOM : '') + now.replaceAll('\n', doc.eol)
        const r = await tting.call('disk.write', { root, path, text, ...(doc.modified_ms === null ? {} : { expect_ms: doc.modified_ms }) })
        if (drafts.get(doc)?.text === now) drafts.set(doc, null)
        return { ...doc, text: now, now, modified_ms: r.modified_ms, from_ms: r.modified_ms }
      },
    },
    /** 앱의 `locales/<lang>.json` 문구. 없는 키는 키 그대로, `{name}` 자리는 vars 로 채운다 */
    t(key, vars = {}) {
      const text = init?.locale_messages?.[key]
      return typeof text === 'string' ? text.replace(/\{(\w+)\}/g, (all, k) => (k in vars ? String(vars[k]) : all)) : key
    },
  }

  post({ kind: 'ready' })
})()
