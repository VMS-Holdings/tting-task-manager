import type { ArgsOf } from '../../api'
import type { BatchJob } from '../../api-types'

/** 있는 작업을 그대로 다시 저장할 값 */
export const saveArgs = (j: BatchJob): ArgsOf<'jobs.save'> => ({
  id: j.id,
  title: j.title,
  prompt: j.prompt,
  recur: j.recur,
  ...(j.model ? { model: j.model } : {}),
  ...(j.effort ? { effort: j.effort } : {}),
  tools: j.tools,
  notify: j.notify,
  skip_empty: j.skip_empty,
  enabled: j.enabled,
})
