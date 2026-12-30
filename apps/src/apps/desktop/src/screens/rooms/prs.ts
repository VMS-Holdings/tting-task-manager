// Run 이 낸 PR: 이름표와 목록 순서 (문구를 쓰지 않는 순수 함수)
import type { PrAsk, Run, RunPr } from '../../api-types'
import type { RunGroup } from './runs'

/** Run 이 낸 PR 모두. `prs` 를 모르는 서버에서는 마지막 PR 하나다 */
export const runPrs = (r: Run): RunPr[] => (r.prs?.length ? r.prs : r.pr_url ? [{ url: r.pr_url, state: null }] : [])

/** `https://github.com/acme/shop/pull/12` → `12` */
export const prNumber = (url: string) => /\/pull\/(\d+)\/?$/.exec(url)?.[1] ?? null

export const prLabel = (url: string) => {
  const n = prNumber(url)
  return n ? `PR #${n}` : 'PR'
}

/** 글에 든 PR 주소. 뒤에 붙은 `/files` · `#…` 는 뗀다 */
export const prUrlIn = (text: string) => /https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/pull\/\d+/.exec(text)?.[0] ?? null

/** GitHub 이 받는 주소 길이(8KB)보다 조금 짧게 잡는다 */
const URL_MAX = 7000

const inPath = (branch: string) => encodeURIComponent(branch).replaceAll('%2F', '/')

/** 제목과 본문을 채운 GitHub 의 새 PR 화면. 본문이 길어 주소에 싣지 못하면 `body` 로 돌려준다 */
export function newPr(a: PrAsk): { url: string; body: string | null } {
  const at = `https://github.com/${a.repo}/compare/${inPath(a.base)}...${inPath(a.branch)}?quick_pull=1&title=${encodeURIComponent(a.title)}`
  const whole = `${at}&body=${encodeURIComponent(a.body)}`
  return whole.length <= URL_MAX ? { url: whole, body: null } : { url: at, body: a.body }
}

/** 끝난 코드 Run 인데 붙은 PR 도, 열어 달라고 한 PR 도 없다 */
export const lacksPr = (r: Run) => r.kind === 'code' && !!r.branch && !r.pr_ask && !runPrs(r).length && ['done', 'failed', 'stopped'].includes(r.state)

/** 아직 머지되지 않은 PR 이 있다 (Draft · 열림). 상태를 읽지 못한 PR 은 치지 않는다 */
export const prPending = (r: Run) => runPrs(r).some((p) => p.state === 'draft' || p.state === 'open')

/** 묶음 안 순서: 마지막으로 바뀐 것이 위. 「완료」 묶음에서는 머지되지 않은 PR 이 있는 Run 이 먼저다 */
export function sortRuns(list: Run[], group: RunGroup): Run[] {
  const first = (r: Run) => (group === 'done' && prPending(r) ? 0 : 1)
  return [...list].sort((a, b) => first(a) - first(b) || b.updated_at.localeCompare(a.updated_at))
}
