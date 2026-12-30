// 파일 화면의 폴더 공유하기와 오려 두기 · 복사해 두기. 오려 둔 것은 다른 폴더로 가도 남는다.
import * as React from 'react'
import { toast } from '@tting-task-manager/ui'
import { fixtureMode, openDisk, pickFolder } from '../../api'
import type { DiskRoot, PluginItem } from '../../api-types'
import { t } from '../../i18n'
import { act } from '../../shell/data'
import { go } from '../../shell/nav'
import { fileRoute, pluginForFile } from './model'

/** 브라우저(고정 자료)에는 폴더를 고르는 OS 창이 없다 */
const FIXTURE_PICK = '/Users/alex/Documents/reports'

export const openRoot = (r: DiskRoot, dir = ''): void => go({ screen: 'disk', key: r.path, ...(dir ? { doc: dir } : {}) })

let opened = 0

/** 파일을 그 확장자를 여는 플러그인으로 연다. 없으면 OS 의 기본 앱에 맡긴다 */
export function openFile(root: string, path: string, plugins: readonly PluginItem[]): void {
  const id = pluginForFile(path.slice(path.lastIndexOf('/') + 1), plugins)
  if (id) go(fileRoute(id, root, path, ++opened))
  else void act(openDisk(root, path, 'open')).then((how) => how === 'revealed' && toast(t('chat.path_revealed'), { level: 'info', description: path }))
}

/** OS 창으로 폴더를 골라 공유하고 바로 연다 */
export async function grantFolder(): Promise<void> {
  const path = (await pickFolder()) ?? (fixtureMode ? FIXTURE_PICK : null)
  if (!path) return
  const made = await act('disk.grant', { path })
  if (made) openRoot(made)
}

export interface Clip {
  root: string
  /** 공유한 폴더 아래 경로들 */
  paths: string[]
  cut: boolean
}

let clip: Clip | null = null
const subs = new Set<() => void>()

export function setClip(next: Clip | null): void {
  clip = next
  subs.forEach((f) => f())
}

const subscribe = (f: () => void) => {
  subs.add(f)
  return () => {
    subs.delete(f)
  }
}

export const useClip = (): Clip | null => React.useSyncExternalStore(subscribe, () => clip)
