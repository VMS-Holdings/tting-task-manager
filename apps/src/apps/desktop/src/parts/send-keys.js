addEventListener('keydown', (e) => { if (!(e.metaKey || e.ctrlKey) || e.defaultPrevented || !'kK,/[]=+-_0'.includes(e.key)) return; e.preventDefault(); parent.postMessage({ kind: 'key', key: e.key, code: e.code, metaKey: e.metaKey, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, altKey: e.altKey }, '*') })
{
  let counting = false
  const tell = (on, key) => parent.postMessage({ kind: 'hold', on, key }, '*')
  const drop = () => { if (counting) tell('cancel'); counting = false }
  addEventListener('keydown', (e) => {
    if (e.repeat) return
    if (e.key !== 'Control' || e.altKey || e.shiftKey || e.metaKey) return drop()
    counting = true
    tell('down', e.key)
  }, true)
  addEventListener('keyup', (e) => { if (counting && e.key === 'Control') tell('up') }, true)
  addEventListener('pointerdown', drop, true)
  addEventListener('blur', drop)
}
