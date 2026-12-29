// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { clean, cleanCss, quoteIn, showImages } from './clean'

const PNG = 'data:image/png;base64,iVBORw0KGgo='

describe('mail HTML', () => {
  it('drops what runs, asks or loads by itself', () => {
    const { body } = clean(`<html><head><title>t</title><base href="https://evil.test"></head><body onload="x()">
      <script>alert(1)</script><p onclick="x()">Hi</p><form action="https://evil.test"><input name="pw"><button>Sign in</button>Text</form>
      <iframe src="https://evil.test"></iframe><svg><script>1</script></svg><a href="javascript:x()">bad</a><a href="https://a.test/x">good</a>
      <img src="x" onerror="x()"><video src="https://evil.test/v"></video><object data="https://evil.test"></object></body></html>`)
    const html = body.outerHTML
    expect(html).not.toMatch(/script|onload|onclick|onerror|<form|<input|<button|<iframe|<svg|<video|<object|<base|<title|evil\.test/i)
    expect(body.textContent).toContain('Text')
    const links = [...body.querySelectorAll('a')]
    expect(links.map((a) => a.getAttribute('href'))).toEqual([null, 'https://a.test/x'])
    expect(links[1]!.title).toBe('https://a.test/x')
  })

  it('keeps the look: body attributes and style sheets', () => {
    const c = clean('<html><head><style media="screen">p { color: red }</style></head><body bgcolor="navy" class="m" onclick="x()"><p>a</p></body></html>')
    expect(c.body.tagName).toBe('BODY')
    expect([c.body.getAttribute('bgcolor'), c.body.className, c.body.hasAttribute('onclick')]).toEqual(['navy', 'm', false])
    expect(c.css).toBe('@media screen {p { color: red }}')
    expect(c.styled).toBe(true)
    expect(clean('<div dir="ltr">Hi <b>there</b></div>').styled).toBe(false)
    expect(clean('<p style="border-color:red">a</p>').styled).toBe(false)
  })

  it('holds remote pictures until asked and removes tracking pixels', () => {
    const c = clean(`<style>.h { background: url('https://a.test/h.png') }</style>
      <img src="https://a.test/1.png" width="300"><img src="//a.test/2.png"><img src="${PNG}">
      <img src="https://a.test/open.gif" width="1" height="1"><img src="https://a.test/hid.gif" style="display:none">
      <table background="http://a.test/bg.png"><tr><td style="color:red;background-image:url(https://a.test/td.png)">x</td></tr></table>`)
    expect(c.remote.sort()).toEqual(['http://a.test/bg.png', 'https://a.test/1.png', 'https://a.test/2.png', 'https://a.test/h.png', 'https://a.test/td.png'])
    const imgs = () => [...c.body.querySelectorAll('img')].map((i) => i.getAttribute('src'))
    expect(imgs()).toEqual([null, null, PNG])
    expect(c.body.querySelector('td')!.getAttribute('style')).toBe('color:red;background-image:none')
    showImages(c.body, { 'https://a.test/1.png': PNG, 'https://a.test/td.png': PNG, 'http://a.test/bg.png': PNG })
    expect(imgs()).toEqual([PNG, null, PNG])
    expect(c.body.querySelector('td')!.getAttribute('style')).toContain(PNG)
    expect(c.body.querySelector('table')!.style.backgroundImage).toContain(PNG)
  })

  it('takes every way to an outside address out of the CSS', () => {
    const css = cleanCss(`<!-- @import url("https://a.test/x.css"); @font-face { src: url(https://a.test/f.woff) }
      a { background: \\75rl(https://a.test/1.png); b: image-set("https://a.test/2.png" 1x) } @media (prefers-color-scheme: dark) { p { color: white } } -->`)
    expect(css).not.toMatch(/url\(|@import|@font-face|<!--|dark/)
    expect(css).toContain('no-image-set(')
    expect(cleanCss(`a{background:url(${PNG})}`)).toBe(`a{background:url("${PNG}")}`)
  })
})

describe('quoted mail in HTML', () => {
  const quote = (html: string) => quoteIn(clean(html).body).map((e) => e.textContent?.trim())
  it.each([
    ['<div>Sure.</div><div class="gmail_quote"><div>On Mon wrote:</div><blockquote>old</blockquote></div>', ['On Mon wrote:old']],
    ['<p>Sure.</p><blockquote type="cite">old</blockquote>', ['old']],
    ['<p>Sure.</p><div id="appendonsend"></div><hr><div>From: a</div><div>old</div>', ['', '', 'From: a', 'old']],
  ])('is found under the answer: %#', (html, text) => expect(quote(html)).toEqual(text))
  it.each([
    '<div class="gmail_quote">---------- Forwarded message ---------<br>old</div>',
    '<div>See</div><div class="gmail_quote">---------- Forwarded message ---------<br>old</div>',
    '<blockquote type="cite">old</blockquote><p>answer below</p>',
    '<p>a</p><blockquote type="cite">old</blockquote><p>answer in between</p>',
    '<p>no quote</p>',
  ])('is left open when it is what there is to read: %#', (html) => expect(quote(html)).toEqual([]))
})
