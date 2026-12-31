// 플러그인 요청: 목록에 없는 것을 적어 tting 팀에 보낸다. 검색 결과가 없는 자리와 목록 끝의 창이 같은 칸을 쓴다
import { Button, Dialog, DialogContent, ErrorLine, Field, Input, Textarea } from '@tting-task-manager/ui'
import { CircleCheck, MessageSquarePlus } from 'lucide-react'
import * as React from 'react'
import { call, errorText } from '../../api'
import { useT } from '../../i18n'

/** `asked` 는 검색하던 말. 사람이 고쳐 쓰기 전까지는 검색을 따라간다 */
export function PluginRequestForm({ asked = '' }: { asked?: string }) {
  const t = useT()
  const [own, setOwn] = React.useState<string | null>(null)
  const [detail, setDetail] = React.useState('')
  const [sending, setSending] = React.useState(false)
  const [error, setError] = React.useState<string | null>(null)
  const [sent, setSent] = React.useState<{ want: string; asked: string } | null>(null)
  const id = React.useId()
  const want = own ?? asked

  const send = async () => {
    setSending(true)
    setError(null)
    try {
      await call('outputs.request_plugin', { want, detail })
      setSent({ want: want.trim(), asked })
      setOwn(null)
      setDetail('')
    } catch (e) {
      setError(errorText(e))
    }
    setSending(false)
  }

  if (sent && sent.asked === asked)
    return (
      <div role="status" data-testid="plugin-request-sent" className="flex flex-col items-start gap-3 rounded-xl border border-line bg-panel p-6">
        <p className="flex items-center gap-2 text-heading font-semibold text-ink [&_svg]:size-5">
          <CircleCheck />
          {t('plugins.request_sent', { want: sent.want })}
        </p>
        <p className="text-sub text-ink2">{t('plugins.request_sent_hint')}</p>
        <Button
          onClick={() => {
            setSent(null)
            setOwn('')
          }}
        >
          {t('plugins.request_more')}
        </Button>
      </div>
    )
  return (
    <form
      data-testid="plugin-request"
      className="flex flex-col gap-4 rounded-xl border border-line bg-panel p-6"
      onSubmit={(e) => {
        e.preventDefault()
        if (want.trim() && !sending) void send()
      }}
    >
      <Field label={t('plugins.request_want')} htmlFor={`${id}-want`}>
        <Input id={`${id}-want`} value={want} onChange={(e) => setOwn(e.target.value)} placeholder={t('plugins.request_want_example')} maxLength={120} />
      </Field>
      <Field label={t('plugins.request_detail')} htmlFor={`${id}-detail`}>
        <Textarea id={`${id}-detail`} rows={4} value={detail} onChange={(e) => setDetail(e.target.value)} placeholder={t('plugins.request_detail_example')} maxLength={4000} />
      </Field>
      {error ? <ErrorLine>{error}</ErrorLine> : null}
      <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
        <p className="min-w-0 flex-1 basis-64 text-meta text-ink2">{t('plugins.request_sends')}</p>
        <Button type="submit" variant="primary" disabled={!want.trim() || sending} aria-busy={sending || undefined}>
          {t(sending ? 'plugins.request_sending' : 'plugins.request_send')}
        </Button>
      </div>
    </form>
  )
}

/** 목록 끝에서 여는 요청 창 */
export function PluginRequestBand() {
  const t = useT()
  const [open, setOpen] = React.useState(false)
  return (
    <section className="flex flex-wrap items-center gap-x-6 gap-y-3 rounded-xl border border-line bg-panel p-5">
      <div className="min-w-0 flex-1 basis-64">
        <h2 className="text-heading font-semibold text-ink">{t('plugins.request_ask')}</h2>
        <p className="mt-0.5 text-sub text-ink2">{t('plugins.request_hint')}</p>
      </div>
      <Button onClick={() => setOpen(true)} data-testid="plugin-request-open">
        <MessageSquarePlus />
        {t('plugins.request')}
      </Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent title={t('plugins.request')} description={t('plugins.request_hint')} closeLabel={t('plugins.close')}>
          <PluginRequestForm />
        </DialogContent>
      </Dialog>
    </section>
  )
}
