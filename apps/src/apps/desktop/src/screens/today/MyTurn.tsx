import { Button, Card, EmptyState, ListRow, Section, SkeletonList } from '@tting-task-manager/ui'
import { ChevronDown, ChevronUp, CornerDownRight, Lightbulb } from 'lucide-react'
import * as React from 'react'
import type { TurnItem } from '../../api-types'
import { useT } from '../../i18n'
import { LiveBadge } from '../../parts/task'
import { isLive, TurnActions, turnDetail, TurnIcon, turnTitle, useOpenTurn } from '../../parts/turn'
import { byTask, page, TURN_SHOWN } from './today'

export interface KnowledgeCount {
  total: number
  onShow: () => void
}

export function MyTurnSection({ items, knowledge, onDone }: { items: TurnItem[] | undefined; knowledge: KnowledgeCount | null; onDone: () => void }) {
  const t = useT()
  const [all, setAll] = React.useState(false)
  const { open, dialog } = useOpenTurn(onDone)
  const { head, rest } = page(byTask(items ?? []), all ? Number.MAX_SAFE_INTEGER : TURN_SHOWN)
  const count = (items?.length ?? 0) + (knowledge ? 1 : 0)
  return (
    <Section title={t('today.turn')} count={items ? count : undefined}>
      <Card className="p-1" data-tour="today-turn" data-testid="my-turn">
        {!items ? <SkeletonList rows={3} className="p-2" /> : null}
        {items && count === 0 ? <EmptyState compact title={t('today.turn_empty')} /> : null}
        {head.map(({ item: i, more }, at) => (
          <ListRow
            key={i.subject}
            data-turn={i.kind}
            leading={more ? <CornerDownRight aria-hidden className="size-4 text-ink2" /> : <TurnIcon kind={i.kind} />}
            title={more ? <span className="text-ink2">{`${t('today.turn_same')} · ${turnDetail(i)}`}</span> : turnTitle(i)}
            subtitle={more ? undefined : turnDetail(i)}
            meta={isLive(i.kind) ? <LiveBadge kind={i.kind} /> : undefined}
            actions={<TurnActions item={i} first={at === 0} onOpen={() => open(i)} onDone={onDone} />}
            onClick={() => open(i)}
          />
        ))}
        {items && (rest > 0 || all) && items.length > TURN_SHOWN ? (
          <Button size="sm" variant="ghost" className="w-full justify-start" onClick={() => setAll(!all)} data-testid="my-turn-more">
            {all ? <ChevronUp /> : <ChevronDown />}
            {all ? t('today.turn_less') : t('today.turn_more', { n: rest })}
          </Button>
        ) : null}
        {knowledge ? (
          <ListRow
            data-turn="knowledge"
            leading={<Lightbulb aria-hidden className="size-4 text-ink2" />}
            title={t('today.turn_check', { n: knowledge.total })}
            subtitle={t('today.conflict')}
            actions={
              <Button size="sm" onClick={knowledge.onShow}>
                {t('today.turn_check_show')}
              </Button>
            }
            onClick={knowledge.onShow}
          />
        ) : null}
      </Card>
      {dialog}
    </Section>
  )
}
