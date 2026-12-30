// 위젯: 식 한 줄을 적으면 바로 계산한다. 숫자 · 사칙연산 · 괄호만 읽는다.
function evaluate(text) {
  const tokens = text.replace(/\s+/g, '').match(/\d+\.?\d*|\.\d+|[-+*/()]/g)
  if (!tokens || tokens.join('') !== text.replace(/\s+/g, '')) return null
  let at = 0
  const peek = () => tokens[at]
  const take = () => tokens[at++]
  const atom = () => {
    const t = take()
    if (t === '(') {
      const v = sum()
      return take() === ')' ? v : NaN
    }
    if (t === '-') return -atom()
    return t === undefined ? NaN : Number(t)
  }
  const product = () => {
    let v = atom()
    while (peek() === '*' || peek() === '/') v = take() === '*' ? v * atom() : v / atom()
    return v
  }
  const sum = () => {
    let v = product()
    while (peek() === '+' || peek() === '-') v = take() === '+' ? v + product() : v - product()
    return v
  }
  const v = sum()
  return at === tokens.length && Number.isFinite(v) ? Math.round(v * 1e10) / 1e10 : null
}

const expr = document.getElementById('expr')
const out = document.getElementById('out')
expr.addEventListener('input', () => {
  const v = expr.value.trim() ? evaluate(expr.value) : null
  out.textContent = v === null ? '' : `= ${v}`
})

window.addEventListener('message', (e) => {
  const m = e.data ?? {}
  if (m.kind === 'init' && typeof m.tokens_css === 'string') document.getElementById('tokens').textContent = `${m.tokens_css}\nhtml, body { background: transparent !important; }`
  if (m.kind === 'init' && typeof m.lang === 'string') document.documentElement.lang = m.lang
  if (m.kind === 'init' && m.locale_messages?.expression) expr.setAttribute('aria-label', m.locale_messages.expression)
  if ((m.kind === 'init' || m.kind === 'theme') && typeof m.theme === 'string') document.documentElement.dataset.theme = m.theme
})
window.parent.postMessage({ kind: 'ready' }, '*')
