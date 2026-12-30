// AI 비서가 묻는 지금 화면(`screen_ask`)에 답한다. 보이는 화면만 읽고, 누르기는 플러그인 화면에서만 한다.
import * as React from 'react'
import { call, errorText } from '../api'
import type { ScreenAsk, ScreenView } from '../api-types'
import { readScreen } from '../parts/read-screen'
import { paneOfFrame, paneOfRef } from './screen-pane'

export const CLIENT = crypto.randomUUID()

const ASSISTANT = '[data-testid="assistant"]'
const SCREEN = '[data-screen]'
const MAX = 6_000
const LABEL_MS = 3_000
const ACT_MS = 8_000
/** 답이 서버의 기다림보다 먼저 가게 남기는 틈 */
const SPARE_MS = 10_000
const PANE_MIN = 500

const shown = (el: Element): boolean => !el.closest('[hidden]') && el.getClientRects().length > 0

const dialogOver = (): HTMLElement | undefined =>
  [...document.querySelectorAll<HTMLElement>('[role="dialog"], [role="alertdialog"]')].filter((d) => !d.closest(`${ASSISTANT}, ${SCREEN}`) && shown(d)).at(-1)

function front(): { root: HTMLElement | null; title: string } {
  const screen = document.querySelector<HTMLElement>(`${SCREEN}:not([hidden])`)
  const plugin = [...(screen?.querySelectorAll('iframe') ?? [])].find((f) => paneOfFrame(f))
  return { root: dialogOver() ?? screen, title: plugin?.title || (screen?.dataset.screen ?? '') }
}

async function view(ask: { max?: number; find?: string | null; ms: number; settle?: boolean }): Promise<ScreenView> {
  const at = front()
  const base = { title: at.title, ...(document.visibilityState === 'hidden' ? { hidden: true } : {}) }
  if (!at.root) return { ...base, text: '' }
  const max = ask.max ?? MAX
  const find = ask.find ?? undefined
  const own = readScreen(at.root, { max, find, skip: ASSISTANT, apart: (f) => paneOfFrame(f) !== undefined })
  const parts = own.text ? [own.text] : []
  for (const frame of own.frames) {
    const pane = paneOfFrame(frame)
    if (!pane) continue
    const left = Math.max(PANE_MIN, max - parts.join('\n').length)
    parts.push(await pane.ask({ op: 'read', prefix: pane.prefix, max: left, find, settle: ask.settle }, ask.ms).catch((e: unknown) => `(${errorText(e)})`))
  }
  return { ...base, text: parts.filter(Boolean).join('\n') }
}

async function use(ask: ScreenAsk): Promise<ScreenView> {
  const ref = ask.ref ?? ''
  const pane = paneOfRef(ref)
  const frame = pane?.frame()
  if (!pane || !frame) throw new Error(`nothing on the screen is ${ref} now; read the screen again`)
  if (dialogOver()) throw new Error('a dialog of the app covers the screen; the user answers it first')
  if (!shown(frame)) throw new Error('the user has moved to another screen; read the screen again')
  const until = Date.now() + ask.ms - SPARE_MS
  const label = await pane.ask({ op: 'label', ref }, LABEL_MS)
  const action = ask.action ?? 'press'
  if (action !== 'scroll') pane.drive(label)
  await pane.ask({ op: 'act', ref, action, value: ask.value ?? undefined }, ACT_MS)
  const asked = await pane.person(until - Date.now())
  return { ...(await view({ max: ask.max, ms: LABEL_MS, settle: asked === 'allowed' })), label, asked }
}

export async function answerScreen(ask: ScreenAsk): Promise<void> {
  if (ask.client !== CLIENT) return
  const answer = await (ask.op === 'use' ? use(ask) : view(ask)).then(
    (value) => ({ id: ask.id, value }),
    (e: unknown) => ({ id: ask.id, error: errorText(e) }),
  )
  await call('assistant.screen_answer', answer).catch((e: unknown) => console.debug('[assistant.screen_answer]', e))
}

/** 지금 자리를 서버에 알려 둔다. 창이 여럿이면 마지막으로 쓴 창이 답한다 */
export function useTellScreen(route: { screen: string }): void {
  React.useEffect(() => {
    const tell = () => void call('assistant.screen', { screen: route, client: CLIENT }).catch((e: unknown) => console.debug('[assistant.screen]', e))
    tell()
    window.addEventListener('focus', tell)
    return () => window.removeEventListener('focus', tell)
  }, [route])
}
