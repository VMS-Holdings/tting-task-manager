// 계산기. 셸과는 창이 뜰 때 한 번(ready → init) 말하고, 그 뒤로는 테마가 바뀔 때만 듣는다.
const KEYS = ['C', '±', '%', '÷', '7', '8', '9', '×', '4', '5', '6', '−', '1', '2', '3', '+', '0', '.', '⌫', '=']
const OPS = { '÷': (a, b) => a / b, '×': (a, b) => a * b, '−': (a, b) => a - b, '+': (a, b) => a + b }
const TYPED = { '/': '÷', '*': '×', '-': '−', Enter: '=', Backspace: '⌫', Escape: 'C' }

const out = document.getElementById('out')
const keys = document.getElementById('keys')
let shown = '0'
let held = null
let op = null
let fresh = true

const show = () => {
  out.textContent = shown
}

function press(key) {
  if (key in OPS) {
    if (op && !fresh) equals()
    held = Number(shown)
    op = key
    fresh = true
  } else if (key === '=') equals()
  else if (key === 'C') [shown, held, op, fresh] = ['0', null, null, true]
  else if (key === '±') shown = String(-Number(shown))
  else if (key === '%') shown = String(Number(shown) / 100)
  else if (key === '⌫') shown = shown.length > 1 ? shown.slice(0, -1) : '0'
  else if (key === '.') {
    if (fresh) [shown, fresh] = ['0.', false]
    else if (!shown.includes('.')) shown += '.'
  } else {
    shown = fresh || shown === '0' ? key : shown + key
    fresh = false
  }
  show()
}

function equals() {
  if (!op || held === null) return
  const n = OPS[op](held, Number(shown))
  shown = Number.isFinite(n) ? String(Math.round(n * 1e10) / 1e10) : '—'
  held = null
  op = null
  fresh = true
}

for (const key of KEYS) {
  const b = document.createElement('button')
  b.type = 'button'
  b.textContent = key
  b.dataset.key = key
  if (key in OPS) b.dataset.op = ''
  b.addEventListener('click', () => press(key))
  keys.append(b)
}

window.addEventListener('keydown', (e) => {
  const key = TYPED[e.key] ?? e.key
  if (KEYS.includes(key)) {
    e.preventDefault()
    press(key)
  }
})

window.addEventListener('message', (e) => {
  const m = e.data ?? {}
  if (m.kind === 'init' && typeof m.tokens_css === 'string') document.getElementById('tokens').textContent = m.tokens_css
  if (m.kind === 'init' && typeof m.lang === 'string') document.documentElement.lang = m.lang
  if ((m.kind === 'init' || m.kind === 'theme') && typeof m.theme === 'string') document.documentElement.dataset.theme = m.theme
})
window.parent.postMessage({ kind: 'ready' }, '*')
