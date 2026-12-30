// 「일할 곳」: 할 일의 Run 이 도는 폴더와 브랜치 (방 머리 · Run 을 시작하는 카드 · Run 작업대).
import { Badge, cn } from '@tting-task-manager/ui'
import { Folder, FolderGit2, TriangleAlert } from 'lucide-react'
import { revealPath } from '../api'
import { useT } from '../i18n'
import { useSettings } from '../screens/settings/useSettings'
import { useLatest } from '../shell/data'
import { CONNECTIONS, go } from '../shell/nav'
import { placeName, projectStateKey, tildePath } from './place'

/** `run` 을 주면 그 Run 이 도는 폴더 · 브랜치, 없으면 새 Run 이 시작할 곳과 PR 을 열 계정이 없다는 알림. `explain` 이면 그 뜻을 글로 적는다 */
export function WorkPlaceLine({ task, run, active = true, label = true, explain, className }: { task: string; run?: string; active?: boolean; label?: boolean; explain?: boolean; className?: string }) {
  const t = useT()
  const place = useLatest('runs.place', run ? { task, run } : { task }, { active, scopes: ['projects', 'tasks', 'runs'] }).data
  const closed = useLatest('runs.pr_access', { task }, { active: active && !run && place?.kind === 'git', scopes: ['projects', 'tasks', 'accounts'] }).data?.closed
  const home = useSettings().data?.paths.home
  if (!place) return null
  const waiting = projectStateKey(place.state)
  const branch = place.branch ? (run ? t('explorer.place_branch', { branch: place.branch }) : place.kind === 'git' ? t('explorer.place_new_branch', { branch: place.branch }) : null) : null
  const line = (
    <button
      type="button"
      data-testid="work-place"
      data-kind={place.kind}
      title={place.error ?? place.path}
      aria-label={`${t('explorer.place')}: ${placeName(place) ?? t('explorer.place_none')}, ${place.path}`}
      onClick={() => void revealPath(place.path)}
      className={cn('flex max-w-full min-w-0 cursor-default items-center gap-1.5 text-left text-meta text-ink2 hover:text-ink [&_svg]:size-3.5 [&_svg]:shrink-0', !closed && className)}
    >
      {place.kind === 'git' ? <FolderGit2 /> : <Folder />}
      {label ? <span className="shrink-0">{t('explorer.place')}</span> : null}
      <span className="shrink-0 font-medium text-ink">{placeName(place) ?? t('explorer.place_none')}</span>
      <span className="min-w-0 truncate font-mono text-min [direction:rtl]">
        <bdi>{tildePath(place.path, home)}</bdi>
      </span>
      {branch ? <span className="shrink-0">{branch}</span> : null}
      {waiting ? <Badge tone={place.state === 'preparing' ? 'neutral' : 'warn'}>{t(waiting)}</Badge> : null}
    </button>
  )
  if (!closed) return line
  return (
    <div className={cn('flex min-w-0 flex-col gap-1', className)}>
      <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
        {line}
        <button type="button" data-testid="pr-closed" title={t('explorer.pr_closed_hint', { repo: closed })} onClick={() => go(CONNECTIONS)} className="cursor-default">
          <Badge tone="warn">
            <TriangleAlert className="size-3" />
            {t('explorer.pr_closed')}
          </Badge>
        </button>
      </div>
      {explain ? <p className="text-meta text-ink2">{t('explorer.pr_closed_hint', { repo: closed })}</p> : null}
    </div>
  )
}
