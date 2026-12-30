export interface ReadOptions {
  max?: number
  /** 번호 앞에 붙는 글자. 비우면 번호를 달지 않는다 */
  prefix?: string
  find?: string
  skip?: string
  /** 출처가 같아도 들어가 읽지 않고 `frames` 로 돌려줄 칸 */
  apart?: (frame: HTMLIFrameElement) => boolean
}

export type ScreenAction = 'press' | 'fill' | 'enter' | 'scroll'

export function readScreen(root: HTMLElement, options?: ReadOptions): { text: string; frames: HTMLIFrameElement[] }
export function labelOf(ref: string): string
export function actOn(ref: string, action: ScreenAction, value?: string): Promise<void>
