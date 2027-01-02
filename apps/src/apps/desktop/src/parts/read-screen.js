// 화면을 글로 읽고 사람 대신 누른다. AI 비서가 보고 있는 화면을 아는 길이 이것 하나다.
// 셸은 이 파일을 불러 제 화면을 읽고, 플러그인 화면에는 셸이 `__sdk/screen.js` 로 끼워 넣는다(플러그인이 할 일은 없다).
// 플러그인이 지킬 것: 누를 것마다 이름, 고른 것은 `aria-selected` 같은 상태, 비서가 읽으면 안 되는 곳은 `data-tting-private`.

const MAX_NODES = 20_000
const NAME_CHARS = 120
const LINE_CHARS = 400
const VALUE_CHARS = 1_500
const OPTIONS = 20
/** 이보다 짧고 누를 것이 없는 덩어리는 한 줄로 잇는다 (목록의 한 줄 같은 것) */
const JOIN_CHARS = 200
const JOIN_NODES = 40
/** 누른 뒤 화면이 이만큼 잠잠하면 다 바뀐 것으로 본다 */
const QUIET_MS = 250
const SETTLE_MS = 3_000

const SKIP = new Set(['SCRIPT', 'STYLE', 'TEMPLATE', 'NOSCRIPT', 'HEAD', 'LINK', 'META', 'TITLE', 'BR', 'HR', 'COL', 'COLGROUP'])
const PRESS_ROLES = new Set(['button', 'link', 'tab', 'checkbox', 'radio', 'switch', 'option', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'treeitem'])
const FIELD_ROLES = new Set(['textbox', 'searchbox', 'combobox', 'spinbutton', 'slider'])
const INPUT_ROLES = { button: 'button', submit: 'button', reset: 'button', image: 'button', checkbox: 'checkbox', radio: 'radio', range: 'slider', search: 'searchbox', number: 'number', file: 'file' }
const PRIVATE = '[data-tting-private]'
const PRIVATE_FIELD = /(^| )(current-password|new-password|one-time-code|cc-[a-z-]+)( |$)/
const MODAL = 'dialog[open], [role="dialog"], [role="alertdialog"]'
const SPECIAL = `a[href], button, input, select, textarea, summary, details, iframe, img, table, label, h1, h2, h3, h4, h5, h6, [role], [contenteditable], [tabindex], ${PRIVATE}`

const viewOf = (el) => el.ownerDocument.defaultView
const flat = (s) => String(s ?? '').replace(/\s+/g, ' ').trim()
const cut = (s, n) => (s.length > n ? `${s.slice(0, n - 1)}…` : s)

/** 한 번 읽는 동안의 계산 값. 같은 요소의 모양을 여러 번 묻는다 */
class Look {
  constructor() {
    this.styles = new Map()
    this.nodes = 0
  }
  style(el) {
    let s = this.styles.get(el)
    if (!s) this.styles.set(el, (s = viewOf(el).getComputedStyle(el)))
    return s
  }
  gone(el) {
    if (SKIP.has(el.tagName) || el.hidden || el.getAttribute('aria-hidden') === 'true') return true
    if (el.parentElement?.tagName === 'DETAILS' && !el.parentElement.open && el.tagName !== 'SUMMARY') return true
    return this.style(el).display === 'none'
  }
  shown(el) {
    return this.style(el).visibility !== 'hidden'
  }
  inline(el) {
    return /^(inline|contents)/.test(this.style(el).display || 'inline')
  }
}

function roleOf(el) {
  const own = el.getAttribute('role')
  if (own) return own.trim().split(/\s+/)[0]
  switch (el.tagName) {
    case 'BUTTON':
      return 'button'
    case 'A':
      return el.hasAttribute('href') ? 'link' : ''
    case 'SUMMARY':
      return 'button'
    case 'SELECT':
      return 'select'
    case 'TEXTAREA':
      return 'textbox'
    case 'INPUT':
      return INPUT_ROLES[el.type] ?? (el.type === 'text' ? 'textbox' : el.type)
    case 'IMG':
      return 'image'
    case 'TR':
      return 'row'
    case 'DIALOG':
      return 'dialog'
    default:
      return el.isContentEditable || el.getAttribute('contenteditable') === 'true' ? 'textbox' : ''
  }
}

const isField = (el, role) => ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName) || FIELD_ROLES.has(role) || (role === 'textbox' && !!el.isContentEditable)
const isPrivate = (el) => el.matches(PRIVATE)
const isSecret = (el) => el.type === 'password' || PRIVATE_FIELD.test(el.getAttribute('autocomplete') ?? '')

/** 역할을 적지 않은 채 손 모양 커서만 준 것도 누를 수 있는 것으로 본다 */
function pressable(look, el, role) {
  if (PRESS_ROLES.has(role)) return true
  if (role || look.style(el).cursor !== 'pointer' || el.tagName === 'LABEL') return false
  const up = el.parentElement
  return !up || look.style(up).cursor !== 'pointer'
}

function textOf(look, el) {
  const parts = ['']
  const walk = (node) => {
    if (node.nodeType === 3) {
      if (look.shown(node.parentElement)) parts[parts.length - 1] += node.data
      return
    }
    if (node.nodeType !== 1 || look.nodes++ > MAX_NODES || isPrivate(node)) return
    if (look.gone(node)) return
    if (node.tagName === 'IMG' || node.tagName === 'svg') {
      parts[parts.length - 1] += ` ${node.getAttribute('alt') ?? node.getAttribute('aria-label') ?? ''} `
      return
    }
    if (['INPUT', 'SELECT', 'TEXTAREA'].includes(node.tagName)) return
    const block = !look.inline(node)
    if (block) parts.push('')
    for (const c of node.childNodes) walk(c)
    if (block) parts.push('')
  }
  for (const c of el.childNodes) walk(c)
  return parts.map(flat).filter(Boolean).join(' · ')
}

function nameOf(look, el, field) {
  const byId = flat(
    (el.getAttribute('aria-labelledby') ?? '')
      .split(/\s+/)
      .map((id) => (id ? (el.ownerDocument.getElementById(id)?.textContent ?? '') : ''))
      .join(' '),
  )
  const label = byId || flat(el.getAttribute('aria-label'))
  if (label) return cut(label, NAME_CHARS)
  if (field) {
    const labels = [...(el.labels ?? [])].map((l) => textOf(look, l)).filter(Boolean)
    const button = el.tagName === 'INPUT' && INPUT_ROLES[el.type] === 'button' ? el.value : ''
    return cut(flat(labels.join(' ') || button || el.getAttribute('placeholder') || el.title || el.name), NAME_CHARS)
  }
  return cut(textOf(look, el) || flat(el.title), NAME_CHARS)
}

function stateOf(el, role) {
  const out = []
  const on = (a) => el.getAttribute(a) === 'true'
  const current = el.getAttribute('aria-current')
  if (on('aria-selected') || on('aria-pressed') || (current && current !== 'false')) out.push('selected')
  if (el.checked === true && (role === 'checkbox' || role === 'radio' || role === 'switch')) out.push('checked')
  else if (on('aria-checked')) out.push('checked')
  const open = el.tagName === 'SUMMARY' ? String(!!el.parentElement?.open) : el.getAttribute('aria-expanded')
  if (open) out.push(open === 'true' ? 'expanded' : 'collapsed')
  if (el.disabled || on('aria-disabled')) out.push('disabled')
  if (el.readOnly || on('aria-readonly')) out.push('readonly')
  return out.length ? ` ${out.join(' ')}` : ''
}

function valueOf(el, role) {
  if (role === 'checkbox' || role === 'radio' || role === 'switch' || role === 'button' || role === 'file') return ''
  if (isSecret(el)) return ' (private)'
  if (el.tagName === 'SELECT') {
    const all = [...el.options].map((o) => flat(o.label || o.text))
    const more = all.length > OPTIONS ? `, … ${all.length - OPTIONS} more` : ''
    return ` = ${JSON.stringify(flat(el.selectedOptions[0]?.label ?? ''))} (options: ${all.slice(0, OPTIONS).join(', ')}${more})`
  }
  const raw = 'value' in el ? el.value : (el.getAttribute('aria-valuetext') ?? el.getAttribute('aria-valuenow') ?? (el.innerText ?? el.textContent).replace(/\n{2,}/g, '\n').trim())
  return raw ? ` = ${JSON.stringify(cut(String(raw), VALUE_CHARS))}` : ''
}

// 번호는 요소가 살아 있는 동안 바뀌지 않는다. 읽고 나서 누르는 사이 화면이 다시 그려져도 같은 것을 가리킨다.
let count = 0
const numbers = new WeakMap()
const elements = new Map()

function refOf(el, prefix) {
  let n = numbers.get(el)
  if (!n) {
    numbers.set(el, (n = ++count))
    elements.set(n, new WeakRef(el))
  }
  return `${prefix}${n}`
}

function elementOf(ref) {
  const el = elements.get(Number(/\d+$/.exec(String(ref))?.[0]))?.deref()
  if (!el?.isConnected) throw new Error(`nothing on the screen is ${ref} now; read the screen again`)
  return el
}

const meet = (a, b) => ({ left: Math.max(a.left, b.left), top: Math.max(a.top, b.top), right: Math.min(a.right, b.right), bottom: Math.min(a.bottom, b.bottom) })
const windowBox = (w) => ({ left: 0, top: 0, right: w.innerWidth, bottom: w.innerHeight })

/** `root` 안의 줄들. `frames` 에는 따로 물어야 하는 칸(출처가 다르거나 `apart`)이 담긴다 */
function linesOf(root, { prefix, skip, apart }) {
  const look = new Look()
  const lines = []
  const frames = []
  let buffer = ''
  let bufferAt = null

  const seen = (el, clip) => {
    const r = el.getBoundingClientRect()
    if (!r.width && !r.height) return true
    return r.right > clip.left && r.left < clip.right && r.bottom > clip.top && r.top < clip.bottom
  }
  const push = (text, el, clip) => {
    const t = cut(text, LINE_CHARS + (text.includes(' = "') ? VALUE_CHARS : 0))
    if (t) lines.push({ text: t, seen: seen(el, clip) })
  }
  const flush = () => {
    const t = flat(buffer)
    if (t && bufferAt) push(t, bufferAt.el, bufferAt.clip)
    buffer = ''
    bufferAt = null
  }
  const ref = (el) => (prefix ? ` [${refOf(el, prefix)}]` : '')

  const pressLine = (el, role, clip) => push(`${role || 'clickable'} ${JSON.stringify(nameOf(look, el, el.tagName === 'INPUT'))}${ref(el)}${stateOf(el, role)}`, el, clip)
  const nested = (el, clip) => {
    for (const c of el.children) if (!look.gone(c)) inside(c, clip)
  }
  const inside = (el, clip) => {
    if (isPrivate(el)) return
    const role = roleOf(el)
    if (isField(el, role)) return fieldLine(el, role, clip)
    if (pressable(look, el, role)) pressLine(el, role, clip)
    nested(el, clip)
  }
  const fieldLine = (el, role, clip) => {
    if (el.type === 'hidden') return
    push(`${role} ${JSON.stringify(nameOf(look, el, true))}${ref(el)}${valueOf(el, role)}${stateOf(el, role)}`, el, clip)
  }
  const blocks = (el) => [...el.children].filter((c) => !look.gone(c) && !look.inline(c))
  /** 누를 것도 제목도 없는 짧은 덩어리. 여러 줄을 담은 것은 줄마다 따로 적는다 */
  const plain = (el) => {
    if ((el.textContent ?? '').length > JOIN_CHARS || el.matches(SPECIAL) || el.querySelector(SPECIAL)) return false
    const all = el.getElementsByTagName('*')
    if (all.length > JOIN_NODES || blocks(el).some((c) => blocks(c).length > 1)) return false
    for (const c of all) if (look.style(c).cursor === 'pointer') return false
    return true
  }

  const visit = (el, clip) => {
    if (look.nodes++ > MAX_NODES || (skip && el.matches(skip)) || look.gone(el)) return
    if (isPrivate(el)) return (flush(), push('(private: not shown to the assistant)', el, clip))
    const role = roleOf(el)
    if (el.tagName === 'IFRAME') {
      flush()
      let body = null
      try {
        body = apart?.(el) ? null : (el.contentDocument?.body ?? null)
      } catch {
      }
      if (body) (into(body, windowBox(body.ownerDocument.defaultView)), flush())
      else if (seen(el, clip)) frames.push(el)
      return
    }
    if (isField(el, role)) return (flush(), look.shown(el) && fieldLine(el, role, clip))
    if (/^H[1-6]$/.test(el.tagName) || role === 'heading') return (flush(), push(`# ${textOf(look, el)}`, el, clip), nested(el, clip))
    if (pressable(look, el, role)) return (flush(), look.shown(el) && pressLine(el, role, clip), nested(el, clip))
    if (role === 'image' || role === 'img' || el.tagName === 'svg' || el.tagName === 'CANVAS') {
      const name = flat(el.getAttribute('alt') ?? el.getAttribute('aria-label') ?? '')
      if (name) (flush(), push(`image ${JSON.stringify(name)}`, el, clip))
      return
    }
    if (role === 'row') {
      flush()
      const cells = [...el.children].filter((c) => !look.gone(c)).map((c) => textOf(look, c))
      if (cells.some(Boolean)) push(`| ${cells.join(' | ')} |`, el, clip)
      return nested(el, clip)
    }
    if (el.tagName === 'LABEL' && el.control) return nested(el, clip)
    if (look.inline(el)) return into(el, clip)
    flush()
    if (plain(el)) return push(textOf(look, el), el, clip)
    if (role === 'dialog' || role === 'alertdialog') push(`dialog ${JSON.stringify(nameOf(look, el, true))}`, el, clip)
    const scrolls = look.style(el).overflowX + look.style(el).overflowY
    const box = el.getBoundingClientRect()
    into(el, /auto|scroll|hidden|clip/.test(scrolls) && box.width && box.height ? meet(clip, box) : clip)
    flush()
  }
  const into = (el, clip) => {
    for (const c of el.childNodes) {
      if (c.nodeType === 1) visit(c, clip)
      else if (c.nodeType === 3 && c.data.trim() && look.shown(el)) {
        buffer += c.data
        bufferAt ??= { el, clip }
      }
    }
  }

  const box = root.getBoundingClientRect()
  const all = windowBox(viewOf(root))
  into(root, box.width && box.height ? meet(all, box) : all)
  flush()
  return { lines, frames }
}

/** 앞을 가린 창이 있으면 그것만 읽는다 */
function topDialog(root) {
  const look = new Look()
  const open = [...root.querySelectorAll(MODAL)].filter((d) => {
    if (d.getAttribute('aria-modal') !== 'true' && !d.matches('dialog[open]')) return false
    for (let el = d; el && el !== root; el = el.parentElement) if (look.gone(el)) return false
    return true
  })
  return open[open.length - 1] ?? null
}

/** 글자 수 안에 담는다. 넘치면 화면 밖으로 밀려난 줄부터 줄 수로 바꾼다 */
function fit(lines, max) {
  const whole = lines.map((l) => l.text).join('\n')
  if (whole.length <= max) return whole
  const out = []
  let hidden = 0
  const mark = () => {
    if (hidden) out.push(`(… ${hidden} more lines scrolled out of view)`)
    hidden = 0
  }
  for (const l of lines) {
    if (l.seen) (mark(), out.push(l.text))
    else hidden++
  }
  mark()
  let size = 0
  const end = out.findIndex((t) => (size += t.length + 1) > max)
  if (end < 0) return out.join('\n')
  return [...out.slice(0, end), `(… ${out.length - end} more lines not included)`].join('\n')
}

/**
 * 화면을 글로 읽는다. `prefix` 를 주면 누를 수 있는 것마다 `[a12]` 같은 번호가 붙는다.
 * `find` 를 주면 그 글이 든 줄만, 화면 밖으로 밀려난 것까지 찾는다.
 */
export function readScreen(root, { max = 6_000, prefix = '', find = '', skip = '', apart } = {}) {
  const dialog = topDialog(root)
  const { lines, frames } = linesOf(dialog ?? root, { prefix, skip, apart })
  if (dialog) lines.unshift({ text: `dialog ${JSON.stringify(nameOf(new Look(), dialog, true))} covers the screen`, seen: true })
  const want = flat(find).toLowerCase()
  const hit = want ? lines.filter((l) => l.text.toLowerCase().includes(want)) : lines
  return { text: fit(want ? hit.map((l) => ({ ...l, seen: true })) : hit, max), frames }
}

const nextTask = (ms) => new Promise((r) => setTimeout(r, ms))

function settled(doc) {
  return new Promise((resolve) => {
    let quiet
    const done = () => {
      clearTimeout(quiet)
      clearTimeout(limit)
      watch.disconnect()
      resolve()
    }
    const again = () => {
      clearTimeout(quiet)
      quiet = setTimeout(done, QUIET_MS)
    }
    const limit = setTimeout(done, SETTLE_MS)
    const watch = new (doc.defaultView.MutationObserver)(again)
    watch.observe(doc, { subtree: true, childList: true, characterData: true, attributes: true })
    again()
  })
}

function flash(el) {
  el.animate?.([{ outline: '2px solid var(--accent, #3b82f6)', outlineOffset: '2px' }, { outline: '2px solid transparent', outlineOffset: '2px' }], { duration: 900 })
}

function press(el) {
  const w = viewOf(el)
  const r = el.getBoundingClientRect()
  const at = { bubbles: true, cancelable: true, composed: true, button: 0, clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 }
  const pointer = (kind, buttons) => (w.PointerEvent ? new w.PointerEvent(kind, { ...at, buttons, pointerId: 1, pointerType: 'mouse', isPrimary: true }) : new w.MouseEvent(kind, at))
  el.dispatchEvent(pointer('pointerdown', 1))
  el.dispatchEvent(new w.MouseEvent('mousedown', { ...at, buttons: 1 }))
  el.dispatchEvent(pointer('pointerup', 0))
  el.dispatchEvent(new w.MouseEvent('mouseup', at))
  if (typeof el.click === 'function') el.click()
  else el.dispatchEvent(new w.MouseEvent('click', at))
}

/** 초점은 옮기지 않는다: 사람이 비서에게 글을 쓰는 중일 수 있다. 초점을 듣는 화면에는 이벤트로만 알린다 */
function fill(el, value) {
  const w = viewOf(el)
  const focus = (kind) => el.dispatchEvent(new w.FocusEvent(kind, { bubbles: kind.startsWith('focus') && kind !== 'focus' }))
  focus('focusin')
  if (el.tagName === 'SELECT') {
    const want = flat(value).toLowerCase()
    const pick = [...el.options].find((o) => flat(o.label || o.text).toLowerCase() === want || o.value.toLowerCase() === want)
    if (!pick) throw new Error(`there is no such option: ${value}`)
    el.value = pick.value
  } else if ('value' in el) {
    const proto = el.tagName === 'TEXTAREA' ? w.HTMLTextAreaElement.prototype : w.HTMLInputElement.prototype
    // React 는 요소에 덮어 둔 setter 로 바뀐 것을 안다. 원래 setter 로 넣어야 input 이벤트를 새 값으로 본다
    Object.getOwnPropertyDescriptor(proto, 'value')?.set?.call(el, value)
    if (value && !el.value) throw new Error(`this ${el.type} field does not take ${JSON.stringify(value)}`)
  } else el.textContent = value
  el.dispatchEvent(new w.InputEvent('input', { bubbles: true, inputType: 'insertReplacementText', data: value }))
  el.dispatchEvent(new w.Event('change', { bubbles: true }))
  focus('focusout')
}

function enter(el) {
  const w = viewOf(el)
  const key = (kind) => el.dispatchEvent(new w.KeyboardEvent(kind, { key: 'Enter', code: 'Enter', keyCode: 13, bubbles: true, cancelable: true }))
  const went = key('keydown')
  key('keyup')
  // 이벤트로 낸 Enter 는 브라우저가 폼을 보내 주지 않는다
  if (went && el.form && el.tagName !== 'TEXTAREA') el.form.requestSubmit?.()
}

export function labelOf(ref) {
  const el = elementOf(ref)
  return nameOf(new Look(), el, isField(el, roleOf(el)))
}

/** 번호로 가리킨 것을 누르거나 채우고, 화면이 다 바뀐 뒤에 돌아온다 */
export async function actOn(ref, action, value = '') {
  const el = elementOf(ref)
  const role = roleOf(el)
  if (el.closest(PRIVATE)) throw new Error('this part of the screen is private; the user does it')
  if (el.disabled || el.getAttribute('aria-disabled') === 'true') throw new Error(`${ref} is disabled`)
  el.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
  if (action !== 'scroll') {
    flash(el)
    if (action === 'press') press(el)
    else {
      if (!isField(el, role)) throw new Error(`${ref} is not a field`)
      if (isSecret(el) || el.type === 'file') throw new Error('this field is private; the user fills it in')
      if (['checkbox', 'radio'].includes(el.type)) throw new Error(`press ${ref} instead of filling it`)
      fill(el, String(value))
      if (action === 'enter') enter(el)
    }
  }
  await nextTask(0)
  await settled(el.ownerDocument)
}

/** 플러그인 칸: 셸이 준 포트로 답한다. 비서가 누른 뒤 사람이 직접 만지면 그 포트로 알리고, 셸이 되물으면 그대로 돌려준다 */
function attach() {
  let driver = null
  const human = (e) => {
    if (!e.isTrusted || !driver) return
    driver.postMessage({ kind: 'human', at: Date.now() })
    driver = null
  }
  window.addEventListener('pointerdown', human, true)
  window.addEventListener('keydown', human, true)
  window.addEventListener('message', (e) => {
    const m = e.data ?? {}
    const port = e.ports[0]
    if (e.source !== window.parent || m.kind !== 'screen' || !port) return
    const read = () => readScreen(document.body, { max: m.max, prefix: m.prefix, find: m.find }).text
    const run = async () => {
      if (m.op === 'label') return { text: labelOf(m.ref) }
      if (m.op === 'act') {
        driver = port
        port.onmessage = (back) => port.postMessage(back.data)
        await actOn(m.ref, m.action, m.value)
        return {}
      }
      if (m.settle) await settled(document)
      return { text: read() }
    }
    run().then(
      (value) => port.postMessage({ kind: 'result', ok: true, value }),
      (err) => port.postMessage({ kind: 'result', ok: false, error: String(err?.message ?? err) }),
    )
  })
}

// 다른 플러그인이 이 화면을 끼워 넣고 셸인 척하지 못하게, 셸이 바로 품은 칸에서만 답한다
if (typeof window !== 'undefined' && window.parent !== window && window.parent === window.top) attach()
