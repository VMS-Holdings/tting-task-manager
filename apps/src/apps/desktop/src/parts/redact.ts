// 팀에 보내는 화면 그림: 가린 곳을 검게 칠해 새 JPEG 으로 다시 만든다. 붙인 원본은 나가지 않는다.
import type { Rect } from '@tting-task-manager/ui'
import type { Picture } from '../api-types'
import { loadImage, MAX_SIDE } from './preview/snap'

/** tting.ai 가 받는 한도 */
const ONE_MAX = 900 * 1024
const ALL_MAX = 3 * 1024 * 1024
/** 앞의 것부터 해 보고 한도에 드는 첫 번째를 쓴다: [긴 변, 품질] */
const TRIES: [number, number][] = [
  [MAX_SIDE, 0.9],
  [MAX_SIDE, 0.75],
  [MAX_SIDE, 0.55],
  [MAX_SIDE / 2, 0.75],
  [MAX_SIDE / 2, 0.4],
]
/** 상자 가장자리에 글자가 비치지 않게 넓히는 폭 */
const PAD = 2

/** 그림이 `count` 장일 때 한 장의 크기 한도 */
export const limitFor = (count: number): number => Math.min(ONE_MAX, Math.floor(ALL_MAX / Math.max(1, count)))

export const bytesIn = (base64: string): number => Math.floor((base64.length * 3) / 4) - (base64.match(/=+$/)?.[0].length ?? 0)

/** 비율로 적힌 상자를 칠할 픽셀로 바꾼다. 어긋나도 덮이도록 바깥으로 넓힌다 */
export function pixels([x, y, w, h]: Rect, width: number, height: number): Rect {
  const left = Math.max(0, Math.floor(x * width) - PAD)
  const top = Math.max(0, Math.floor(y * height) - PAD)
  const right = Math.min(width, Math.ceil((x + w) * width) + PAD)
  const bottom = Math.min(height, Math.ceil((y + h) * height) + PAD)
  return [left, top, right - left, bottom - top]
}

export async function redact(url: string, covers: Rect[], limit: number): Promise<Picture> {
  const img = await loadImage(url)
  const w0 = img.naturalWidth || 1200
  const h0 = img.naturalHeight || 800
  const c = document.createElement('canvas')
  const g = c.getContext('2d')!
  for (const [side, quality] of TRIES) {
    const k = Math.min(1, side / Math.max(w0, h0))
    c.width = Math.max(1, Math.round(w0 * k))
    c.height = Math.max(1, Math.round(h0 * k))
    // JPEG 에는 투명이 없다
    g.fillStyle = 'white'
    g.fillRect(0, 0, c.width, c.height)
    g.drawImage(img, 0, 0, c.width, c.height)
    g.fillStyle = 'black'
    for (const r of covers) g.fillRect(...pixels(r, c.width, c.height))
    const data = c.toDataURL('image/jpeg', quality).split(',')[1] ?? ''
    if (data && bytesIn(data) <= limit) return { mime: 'image/jpeg', data }
  }
  throw new Error('the picture is too large')
}
