// 플러그인 화면과 설정의 플러그인 메뉴가 같이 쓰는 목록.
import { useLatest } from '../../shell/data'
import { mergeEntries } from './model'

export function usePluginData(active = true) {
  const list = useLatest('plugins.list', {}, { active, scopes: ['plugins', 'settings'] })
  const catalog = useLatest('plugins.catalog', {}, { active, scopes: ['plugins'] })
  const reload = () => {
    list.reload()
    catalog.reload()
  }
  return { list, catalog, reload, entries: mergeEntries(list.data?.items ?? [], catalog.data) }
}
