// 다른 화면 옆에 여는 할 일: 머리와 대화, Run 을 고르면 그 Run. 작업 현황의 오른쪽과 보드의 옆 칸이 같이 쓴다
import { SkeletonList } from '@tting-task-manager/ui'
import * as React from 'react'
import { useLive } from '../../parts/live'
import { go, outputRoute } from '../../shell/nav'
import { RunBench } from './RunBench'
import { NO_OUTPUTS, NO_RUNS, TaskChat, useTaskRoom } from './TaskChat'

export function TaskSide({ task, run = null, active, headed, tools }: { task: string; run?: string | null; active: boolean; headed?: boolean; tools?: React.ReactNode }) {
  const { detail, runs, outputs } = useTaskRoom(task, active)
  const { kinds, waits } = useLive(active)
  const [at, setAt] = React.useState(run)
  const list = runs.data?.items ?? NO_RUNS
  const items = outputs.data?.items ?? NO_OUTPUTS
  const current = at ? list.find((r) => r.id === at) : undefined
  if (at && !runs.data) return <SkeletonList className="p-4" rows={6} />
  if (current) return <RunBench key={current.id} taskRef={task} runs={list} run={current} outputs={items} active={active} reload={runs.reload} tools={tools} onRun={setAt} outputsOpen />
  return <TaskChat taskRef={task} detail={detail} live={kinds.get(task)} waits={waits.has(task)} headed={headed} outputs={items} active={active} seen={active} compact onOutput={(id) => go(outputRoute(task, id))} tools={tools} />
}
