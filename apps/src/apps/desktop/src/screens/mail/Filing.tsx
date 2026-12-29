// 메일 정리의 고르는 창: 라벨 붙이고 떼기 · 폴더로 옮기기 · 다시 알릴 때.
import { Button, cn, CommandDialog, CommandEmpty, CommandInput, CommandItem, CommandList, Dialog, DialogContent, Field, Input, MenuItem, MenuSeparator } from '@tting-task-manager/ui'
import { CalendarClock, Check, Minus, Moon, Plus, Sofa, Sunrise, Undo2, type LucideIcon } from 'lucide-react'
import * as React from 'react'
import type { MailInbox } from '../../api-types'
import { useT } from '../../i18n'
import { act } from '../../shell/data'
import { folderHue } from './Boxes'
import { type Group, type SnoozeKey, snoozeTimes, weekdayTime } from './model'

/** 고를 때의 대상(`groups`)을 쥐고 있다. 라벨을 떼어 목록에서 빠져도 다음 메일로 넘어가지 않는다 */
export interface Filing {
  inbox: MailInbox
  groups: Group[]
}

export function FolderPicker({ filing: { inbox, groups }, onLabel, onFolder, onClose }: { filing: Filing; onLabel: (groups: Group[], name: string, on: boolean) => void; onFolder: (groups: Group[], name: string) => void; onClose: () => void }) {
  const t = useT()
  const [q, setQ] = React.useState('')
  const [busy, setBusy] = React.useState(false)
  /** 여기서 바꾼 라벨 */
  const [changed, setChanged] = React.useState<Record<string, boolean>>({})
  const name = q.trim()
  const text = name.toLowerCase()
  const shown = inbox.folders.filter((f) => f.name.toLowerCase().includes(text))
  const has = (g: Group, folder: string) => (inbox.labels ? g.labels.includes(folder) : g.place === 'folder' && g.folder === folder)
  const count = (folder: string): number => (folder in changed ? (changed[folder] ? groups.length : 0) : groups.filter((g) => has(g, folder)).length)
  const pick = (folder: string) => {
    if (!inbox.labels) {
      onFolder(groups, folder)
      return onClose()
    }
    const on = count(folder) < groups.length
    setChanged({ ...changed, [folder]: on })
    onLabel(groups, folder, on)
  }
  const add = async () => {
    setBusy(true)
    const made = await act('mail.folder_add', { account: inbox.key, name })
    setBusy(false)
    if (!made) return
    setQ('')
    pick(made.name)
  }
  const label = t(inbox.labels ? 'mail.label_as' : 'mail.move_to_folder')
  return (
    <CommandDialog open onOpenChange={(o) => !o && onClose()} label={label} shouldFilter={false}>
      <CommandInput value={q} onValueChange={setQ} placeholder={label} />
      {/* 줄을 눌러도 글자는 계속 찾기 칸에 들어간다 */}
      <CommandList onMouseDown={(e) => e.preventDefault()}>
        <CommandEmpty>{t(inbox.labels ? 'mail.labels_empty' : 'mail.folders_empty')}</CommandEmpty>
        {shown.map((f) => {
          const n = count(f.name)
          return (
            <CommandItem
              key={f.name}
              value={f.name}
              aria-checked={n === 0 ? false : n === groups.length ? true : 'mixed'}
              icon={<span aria-hidden className={cn('mx-1 size-2 shrink-0 rounded-full bg-current', folderHue(f.name))} />}
              meta={n ? n === groups.length ? <Check className="size-4" /> : <Minus className="size-4" /> : undefined}
              onSelect={() => pick(f.name)}
            >
              {f.name}
            </CommandItem>
          )
        })}
        {name && !inbox.folders.some((f) => f.name.toLowerCase() === text) ? (
          <CommandItem value={`+${name}`} disabled={busy} icon={<Plus />} onSelect={() => void add()}>
            {t(inbox.labels ? 'mail.label_new' : 'mail.folder_new', { name })}
          </CommandItem>
        ) : null}
      </CommandList>
    </CommandDialog>
  )
}

const SNOOZE: Record<SnoozeKey, LucideIcon> = { evening: Moon, tomorrow: Sunrise, weekend: Sofa, next_week: CalendarClock }

/** 다시 알릴 때를 고르는 메뉴 항목들 */
export function SnoozeItems({ until, onSnooze, onCustom }: { until: string | null; onSnooze: (at: string | null) => void; onCustom: () => void }) {
  const t = useT()
  return (
    <>
      {snoozeTimes().map(({ key, at }) => {
        const Icon = SNOOZE[key]
        return (
          <MenuItem key={key} shortcut={weekdayTime(at)} onSelect={() => onSnooze(at.toISOString())}>
            <Icon />
            {t(`mail.snooze_${key}`)}
          </MenuItem>
        )
      })}
      <MenuSeparator />
      <MenuItem onSelect={onCustom}>
        <CalendarClock />
        {t('mail.snooze_pick')}
      </MenuItem>
      {until ? (
        <MenuItem onSelect={() => onSnooze(null)}>
          <Undo2 />
          {t('mail.snooze_off')}
        </MenuItem>
      ) : null}
    </>
  )
}

const two = (n: number) => String(n).padStart(2, '0')
const dayOf = (d: Date) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`

export function SnoozeDialog({ until, onSnooze, onClose }: { until: string | null; onSnooze: (at: string) => void; onClose: () => void }) {
  const t = useT()
  const [start] = React.useState(() => (until ? new Date(until) : snoozeTimes().find((x) => x.key === 'tomorrow')!.at))
  const [day, setDay] = React.useState(dayOf(start))
  const [time, setTime] = React.useState(`${two(start.getHours())}:${two(start.getMinutes())}`)
  const at = new Date(`${day}T${time}`)
  const ok = !Number.isNaN(at.getTime()) && at.getTime() > Date.now()
  const save = () => {
    if (!ok) return
    onSnooze(at.toISOString())
    onClose()
  }
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        width="sm"
        title={t('mail.snooze_title')}
        description={t('mail.snooze_hint')}
        closeLabel={t('common.close')}
        footer={
          <Button variant="primary" disabled={!ok} onClick={save}>
            {t('common.save')}
          </Button>
        }
      >
        <form
          className="flex gap-3"
          onSubmit={(e) => {
            e.preventDefault()
            save()
          }}
        >
          <Field label={t('mail.snooze_day')} htmlFor="snooze-day">
            <Input id="snooze-day" type="date" min={dayOf(new Date())} value={day} onChange={(e) => setDay(e.target.value)} />
          </Field>
          <Field label={t('mail.snooze_time')} htmlFor="snooze-time">
            <Input id="snooze-time" type="time" value={time} onChange={(e) => setTime(e.target.value)} />
          </Field>
          <button type="submit" hidden />
        </form>
      </DialogContent>
    </Dialog>
  )
}
