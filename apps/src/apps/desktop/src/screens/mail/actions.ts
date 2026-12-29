// 고른 메일에 하는 일: 옮기기 · 스팸 · 다시 알림 · 라벨 · 폴더 · 읽음 · 별표. 화면에 먼저 보이고, 옮긴 것은 되돌릴 수 있다.
import { toast } from '@tting-task-manager/ui'
import type { MailDone, MailInbox, MailMark, MailPlace } from '../../api-types'
import { t, tKey } from '../../i18n'
import { pushUndo } from '../../shell/undo'
import { folderTitle } from './Boxes'
import type { Filing } from './Filing'
import { type Group, mailTime, undoOf } from './model'
import type { Does, Now } from './Reader'

type Goal = Exclude<MailPlace, 'gone' | 'folder'>

const SAID = {
  inbox: ['mail.restored', 'mail.restored_many'],
  archive: ['mail.archived', 'mail.archived_many'],
  spam: ['mail.spammed', 'mail.spammed_many'],
  trash: ['mail.trashed', 'mail.trashed_many'],
} as const

interface Args {
  groups: Group[]
  inboxes: MailInbox[]
  mark: (p: MailMark, undoes?: MailMark) => Promise<MailDone | null>
  /** 옮긴 메일이 목록에서 빠지면 다음 메일을 고른다 */
  leave: (p: MailMark) => void
  /** 읽음을 손으로 바꿨다 */
  onRead: () => void
}

export interface Actions {
  now: Now | null
  does: Does
  /** 라벨을 붙이거나 폴더로 옮길 대상. 계정이 여럿이거나 옮길 수 없으면 없다 */
  filing: Filing | null
  toFolder: (groups: Group[], folder: string) => void
  label: (groups: Group[], name: string, on: boolean) => void
}

const all = (groups: Group[]): string[] => groups.flatMap((g) => g.ids)

function nowOf(groups: Group[]): Now | null {
  if (!groups.length) return null
  const got = groups.filter((g) => g.received)
  const every = (p: MailPlace) => got.length > 0 && got.every((g) => g.place === p)
  return {
    place: every('trash') ? 'trash' : every('spam') ? 'spam' : got.some((g) => g.place === 'inbox') ? 'inbox' : 'archive',
    unread: got.some((g) => g.unread),
    flagged: groups.every((g) => g.flagged),
    received: got.length > 0,
    snoozed: got.every((g) => g.snoozed_until) ? (got[0]?.snoozed_until ?? null) : null,
  }
}

export function actionsFor({ groups, inboxes, mark, leave, onRead }: Args): Actions {
  const now = nowOf(groups)
  const inboxOf = (g: Group) => inboxes.find((i) => i.key === g.account)

  /** 옮기거나 라벨을 고치고 되돌리기를 남긴다 */
  const change = (of: Group[], what: Omit<MailMark, 'ids'>, said: string) => {
    const did: MailMark = { ids: all(of), ...what }
    const done = mark(did)
    leave(did)
    pushUndo(said, async () => {
      const got = await done
      if (!got) return undefined
      const back = await Promise.all(undoOf(got, did).map((p) => mark(p, did)))
      return back.every(Boolean) || undefined
    })
  }
  const movable = (of: Group[]): boolean => {
    const stuck = of.find((g) => !inboxOf(g)?.can_move)
    if (stuck) toast(tKey('server.error.mail_move_off', { account: inboxOf(stuck)?.name ?? '' }), { level: 'warn' })
    return of.length > 0 && !stuck
  }
  const move = (place: Goal) => {
    const of = groups.filter((g) => g.received && g.place !== place)
    if (movable(of)) change(of, { place }, of.length > 1 ? t(SAID[place][1], { n: of.length }) : t(SAID[place][0]))
  }
  const snooze = (at: string | null) => {
    const of = groups.filter((g) => g.received && g.place === 'inbox')
    if (!of.length) return
    const did: MailMark = { ids: all(of), snooze: at }
    const done = mark(did)
    leave(did)
    pushUndo(at ? t('mail.snoozed_until', { at: mailTime(at) }) : t('mail.snooze_stopped'), async () => {
      if (!(await done)) return undefined
      const back = await Promise.all(of.map((g) => mark({ ids: g.ids, snooze: g.snoozed_until }, did)))
      return back.every(Boolean) || undefined
    })
  }

  const own = groups.filter((g) => g.received)
  const inbox = own[0] && inboxOf(own[0])
  return {
    now,
    does: {
      archive: () => move('archive'),
      inbox: () => move('inbox'),
      spam: () => move('spam'),
      trash: () => move('trash'),
      snooze,
      // 안 읽음은 마지막에 받은 한 통에만 단다
      read: () => {
        onRead()
        void mark(now?.unread ? { ids: all(groups), seen: true } : { ids: own.map((g) => g.last), seen: false })
      },
      star: () => void mark(now?.flagged ? { ids: all(groups), flagged: false } : { ids: groups.map((g) => g.last), flagged: true }),
    },
    filing: inbox?.can_move && own.every((g) => g.account === inbox.key) ? { inbox, groups: own } : null,
    toFolder: (of, folder) => {
      const moving = of.filter((g) => g.place !== 'folder' || g.folder !== folder)
      if (moving.length) change(moving, { place: 'folder', folder }, t('mail.moved_to', { name: folderTitle(inboxOf(moving[0]!), folder) }))
    },
    label: (of, name, on) => change(of, { label: { name, on } }, t(on ? 'mail.labeled' : 'mail.unlabeled', { name: folderTitle(of[0] && inboxOf(of[0]), name) })),
  }
}
