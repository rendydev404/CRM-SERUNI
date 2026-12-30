import { keepPreviousData, useMutation, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { toast } from 'sonner'
import { ApiError, api } from '@/api/client'
import { useMe } from '@/api/me'
import type { WaLimitsInput } from '@/api/types/WaLimitsInput'
import type { WaPage } from '@/api/types/WaPage'
import type { WaRow } from '@/api/types/WaRow'
import type { WaRule } from '@/api/types/WaRule'
import type { WaRuleInput } from '@/api/types/WaRuleInput'
import type { WaSender } from '@/api/types/WaSender'
import type { WaSettings } from '@/api/types/WaSettings'
import type { WaTemplate } from '@/api/types/WaTemplate'
import type { WaTestInput } from '@/api/types/WaTestInput'
import { PageTitle } from '@/app/Shell'
import { angka, CHANNEL, rp, tglJam } from '@/lib/format'
import { useLive } from '@/lib/live'
import { KIND, kindLabel } from '@/lib/rules'
import { FIELDS } from '@/lib/template'
import { waRoute } from '@/router'
import { Button, Card, cx, Dialog, Empty, ErrorBox, Field, Input, Pager, Select, Skeleton, Switch, WaChip } from '@/ui'
import { Search } from '@/ui/Search'
import { Bubble } from './Templates'

const TABS = [
  [undefined, 'Semua', 'all'],
  ['scheduled', 'Menunggu', 'scheduled'],
  ['sent', 'Terkirim', 'sent'],
  ['read', 'Dibaca', 'read'],
  ['failed', 'Gagal', 'failed'],
  ['skipped', 'Tidak dikirim', 'skipped'],
] as const

export default function WhatsApp() {
  const s = waRoute.useSearch()
  const navigate = waRoute.useNavigate()
  const live = useLive()
  const q = useQuery({ queryKey: ['wa', s], queryFn: ({ signal }) => api.get<WaPage>('/wa', s, signal), placeholderData: keepPreviousData, refetchInterval: live ? 60_000 : 15_000 })
  const d = q.data
  if (q.isError && !d) return <ErrorBox error={q.error} retry={() => q.refetch()} />
  if (!d) return <Skeleton />
  return (
    <>
      <PageTitle title="Otomasi WhatsApp" note="Sistem memilih pesan untuk tiap customer dari keadaan pesanannya. Balasannya dijawab AI ChatGerCep." />
      <div className="grid gap-5">
        <State d={d} />
        <Rules d={d} />
        <Card>
          <div className="flex flex-col gap-3 p-3 xl:flex-row xl:items-center xl:justify-between">
            <nav aria-label="Status pesan" data-tour="wa-list" className="flex gap-1 overflow-x-auto [scrollbar-width:none]">
              {TABS.map(([k, label, c]) => (
                <Link key={label} to="/whatsapp" search={{ ...s, status: k, page: undefined }} className="tab" data-on={s.status === k} aria-current={s.status === k ? 'page' : undefined}>
                  {label} <span>{angka(d.counts[c])}</span>
                </Link>
              ))}
            </nav>
            <Search value={s.q} onChange={(v) => navigate({ search: { ...s, q: v, page: undefined }, replace: true })} label="Cari nama atau nomor HP" />
          </div>
          {d.rows.length === 0 ? (
            <Empty title={s.q ? 'Tidak ada yang cocok' : 'Belum ada pesan di sini'}>{!s.q && 'Pesan masuk sendiri begitu ada customer yang keadaannya cocok.'}</Empty>
          ) : (
            <ul className={cx(q.isPlaceholderData && 'opacity-60')}>
              {d.rows.map((r) => (
                <Message key={r.id} r={r} />
              ))}
            </ul>
          )}
          <Pager page={d.page} perPage={d.per_page} total={d.total} onPage={(p) => navigate({ search: { ...s, page: p } })} />
        </Card>
      </div>
    </>
  )
}

function Message({ r }: { r: WaRow }) {
  const act = useMutation({ mutationFn: (a: 'retry' | 'cancel') => api.post(`/wa/${r.id}/${a}`), onError: (e) => toast.error(e.message) })
  const can = r.status === 'scheduled' ? 'cancel' : r.status === 'failed' || r.status === 'skipped' ? 'retry' : null
  return (
    <li className="grid gap-x-6 gap-y-1.5 border-t px-4 py-3.5 sm:px-5 md:grid-cols-[15rem_1fr_auto] md:items-start">
      <div className="min-w-0">
        <Link to="/customer/$id" params={{ id: r.customer_id }} className="block truncate font-semibold hover:underline">
          {r.name}
        </Link>
        <span className="text-[13px] text-muted">
          {r.phone}, {CHANNEL[r.channel] ?? r.channel}
        </span>
      </div>
      <div className="min-w-0 text-[13.5px]">
        <p className="font-semibold">{kindLabel(r.kind)}</p>
        {r.body && <p className="line-clamp-2">{r.body}</p>}
        {r.error && <p className="text-bad">{r.error}</p>}
      </div>
      <div className="flex items-center gap-3 md:justify-end">
        <div className="md:text-right">
          <WaChip status={r.status} />
          {r.status !== 'scheduled' && <span className="ml-2 text-[13px] whitespace-nowrap text-muted md:ml-0 md:block">{tglJam(r.at)}</span>}
        </div>
        {can && (
          <Button small busy={act.isPending} className="ml-auto" onClick={() => act.mutate(can)}>
            {can === 'cancel' ? 'Jangan kirim' : 'Kirim lagi'}
          </Button>
        )}
      </div>
    </li>
  )
}

function State({ d }: { d: WaPage }) {
  const s = d.settings
  const admin = useMe().role === 'admin'
  const [limits, setLimits] = useState(false)
  const [test, setTest] = useState(false)
  const ready = d.rules.filter((r) => r.enabled && !r.problem)
  const toggle = useMutation({ mutationFn: () => api.put<WaSettings>('/wa/enabled', { enabled: !s.enabled }), onSuccess: (r) => toast.success(r.enabled ? 'Pengiriman dinyalakan.' : 'Pengiriman dimatikan.'), onError: (e) => toast.error(e.message) })
  const sender = useQuery({ queryKey: ['wa-sender'], queryFn: ({ signal }) => api.get<WaSender | null>('/wa/sender', undefined, signal), enabled: d.connected, staleTime: 60_000, retry: false }).data
  const todo = !d.connected ? 'API key SendWia belum dipasang di server.' : !ready.length ? 'Belum ada jenis pesan yang siap. Pilih templatenya di bawah.' : null
  return (
    <section className="card grid lg:grid-cols-2" data-tour="wa">
      <div className="flex flex-col items-start gap-3 p-4 sm:p-5">
        <h2 className="flex items-center gap-2.5 text-[17px]">
          <i className={cx('size-2.5 rounded-full', s.enabled ? 'bg-(--ok)' : 'bg-muted/50')} />
          Pengiriman {s.enabled ? 'menyala' : 'mati'}
        </h2>
        {s.paused_reason && <p className="rounded-lg bg-(--bad-soft) px-3.5 py-2.5 text-[13.5px] text-bad">Berhenti sendiri: {s.paused_reason}</p>}
        <p className="text-muted">
          {todo ?? `Pukul ${String(s.start_hour).padStart(2, '0')}.00 sampai ${String(s.end_hour).padStart(2, '0')}.00 WIB, paling banyak ${angka(s.daily_limit)} pesan per hari. Hari ini terkirim ${angka(d.counts.today)}.`}
        </p>
        {d.connected && !d.live && <p className="rounded-lg bg-(--warn-soft) px-3.5 py-2.5 text-[13.5px] text-warn">Pengiriman ke customer dikunci di server ini, supaya data contoh tidak terkirim ke orang sungguhan.</p>}
        {sender && (
          <p className="num text-[13.5px]">
            Dikirim dari <strong>{sender.name}</strong>, {sender.phone}
            {!sender.online && <span className="text-bad"> (terputus di SendWia)</span>}
            {sender.balance !== null && (
              <>
                . Saldo SendWia <strong>{rp(sender.balance)}</strong>
              </>
            )}
          </p>
        )}
        {admin && (
          <div className="mt-auto flex flex-wrap gap-2 pt-1">
            {(s.enabled || (!todo && d.live)) && (
              <Button tone={s.enabled ? undefined : 'main'} busy={toggle.isPending} onClick={() => toggle.mutate()}>
                {s.enabled ? 'Matikan' : 'Nyalakan pengiriman'}
              </Button>
            )}
            <Button onClick={() => setLimits(true)}>Jam dan batas</Button>
            {!todo && <Button onClick={() => setTest(true)}>Kirim tes</Button>}
          </div>
        )}
      </div>
      <div className="grid content-start gap-3 border-t p-4 text-[14px] sm:p-5 lg:border-t-0 lg:border-l">
        <h3 className="text-[13.5px] font-semibold text-muted">Supaya customer tidak terganggu</h3>
        <ul className="grid list-disc gap-1.5 pl-5 text-muted">
          <li>Satu orang paling banyak satu pesan per hari.</li>
          <li>Satu jenis pesan hanya sekali untuk pesanan yang sama.</li>
          <li>Pesan sejenis yang sudah dikirim ERP tidak diulang.</li>
          <li>Yang membalas STOP tidak dikirimi lagi.</li>
        </ul>
        <p className="border-t pt-3 text-[13.5px] text-muted">
          Berlaku untuk customer yang nomor HP-nya diketahui, misalnya dari WhatsApp Retail dan Seller. Pembeli Shopee tidak bisa dikirimi karena nomornya disensor.
        </p>
      </div>
      {limits && <Limits s={s} onClose={() => setLimits(false)} />}
      {test && <Test rules={ready} onClose={() => setTest(false)} />}
    </section>
  )
}

/** Empat jenis pesan. Semuanya aktif bersamaan; sistem yang memilih. */
function Rules({ d }: { d: WaPage }) {
  const admin = useMe().role === 'admin'
  const list = useQuery({ queryKey: ['templates'], queryFn: ({ signal }) => api.get<WaTemplate[]>('/wa/templates', undefined, signal) }).data ?? []
  const save = useMutation({ mutationFn: ({ kind, ...p }: WaRuleInput & { kind: string }) => api.put(`/wa/rules/${kind}`, p), onError: (e) => toast.error(e.message) })
  // Yang belum disetujui Meta atau penandanya belum diisi tidak bisa dipilih.
  const usable = list.filter((t) => t.status === 'APPROVED' && t.sendable && t.params.every((p) => FIELDS[p]))
  return (
    <ul className="grid gap-5 md:grid-cols-2" data-tour="wa-rules">
      {d.rules.map((r) => (
        <li key={r.kind} className="card flex flex-col">
          <div className="flex items-start gap-4 p-4 pb-3 sm:px-5">
            <div className="min-w-0 flex-1">
              <h2 className="text-[15px]">{kindLabel(r.kind)}</h2>
              <p className="text-[13px] text-muted">{KIND[r.kind]?.when}</p>
            </div>
            <Switch on={r.enabled} label={`Pesan ${kindLabel(r.kind)}`} busy={!admin || (save.isPending && save.variables.kind === r.kind)} onChange={(enabled) => save.mutate({ kind: r.kind, enabled })} />
          </div>
          <div className={cx('flex-1 px-4 sm:px-5', !r.enabled && 'opacity-55')}>
            {r.template ? <Bubble body={r.template.body} footer={r.template.footer} params={r.template.params} /> : <p className="rounded-lg bg-(--warn-soft) px-3.5 py-2.5 text-[13.5px] text-warn">{r.problem} Pesan jenis ini belum dikirim.</p>}
            {r.template && r.problem && <p className="mt-2 text-[13px] text-bad">{r.problem}</p>}
          </div>
          <div className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-2 border-t p-3 sm:px-5">
            {admin && (
              <Select aria-label={`Template untuk ${kindLabel(r.kind)}`} className="min-w-0 flex-1 basis-56" value={r.template?.id ?? ''} disabled={save.isPending} onChange={(e) => save.mutate({ kind: r.kind, template_id: Number(e.target.value) })}>
                {!r.template && <option value="">Pilih template</option>}
                {r.template && !usable.some((t) => t.id === r.template!.id) && <option value={r.template.id}>{r.template.name}</option>}
                {usable.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </Select>
            )}
            <span className="num text-[13px] text-muted">
              {angka(r.waiting)} menunggu, {angka(r.sent)} terkirim
            </span>
          </div>
        </li>
      ))}
    </ul>
  )
}

function Limits({ s, onClose }: { s: WaSettings; onClose: () => void }) {
  const [f, setF] = useState<WaLimitsInput>({ daily_limit: s.daily_limit, start_hour: s.start_hour, end_hour: s.end_hour })
  const save = useMutation({ mutationFn: () => api.put('/wa/limits', f), onSuccess: () => (toast.success('Jam dan batas disimpan.'), onClose()) })
  const err = save.error instanceof ApiError ? save.error.fields : {}
  const num = (k: keyof WaLimitsInput) => ({ type: 'number', value: f[k], onChange: (e: { target: { value: string } }) => setF({ ...f, [k]: Math.max(0, Math.trunc(Number(e.target.value) || 0)) }) })
  return (
    <Dialog title="Jam dan batas kirim" onClose={onClose}>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          save.mutate()
        }}
      >
        <div className="grid grid-cols-2 gap-3">
          <Field label="Mulai jam" error={err.start_hour}>{(x) => <Input min={0} max={23} {...num('start_hour')} {...x} />}</Field>
          <Field label="Sampai jam" error={err.end_hour}>{(x) => <Input min={1} max={24} {...num('end_hour')} {...x} />}</Field>
        </div>
        <Field label="Pesan per hari" error={err.daily_limit}>{(x) => <Input min={1} max={100000} {...num('daily_limit')} {...x} />}</Field>
        {save.isError && Object.keys(err).length === 0 && (
          <p role="alert" className="font-medium text-bad">
            {save.error.message}
          </p>
        )}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>Kembali</Button>
          <Button type="submit" tone="main" busy={save.isPending}>
            Simpan
          </Button>
        </div>
      </form>
    </Dialog>
  )
}

function Test({ rules, onClose }: { rules: WaRule[]; onClose: () => void }) {
  const [phone, setPhone] = useState('')
  const [kind, setKind] = useState(rules[0]?.kind ?? '')
  const send = useMutation({ mutationFn: () => api.post('/wa/test', { phone, kind } satisfies WaTestInput), onSuccess: () => (toast.success('Pesan tes terkirim. Cek WhatsApp Anda.'), onClose()) })
  return (
    <Dialog title="Kirim tes ke nomor sendiri" onClose={onClose}>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          send.mutate()
        }}
      >
        <Field label="Jenis pesan">
          {(x) => (
            <Select value={kind} onChange={(e) => setKind(e.target.value)} {...x}>
              {rules.map((r) => (
                <option key={r.kind} value={r.kind}>
                  {kindLabel(r.kind)}
                </option>
              ))}
            </Select>
          )}
        </Field>
        <Field label="Nomor WhatsApp" error={send.error?.message} hint="Memakai data contoh dan tidak masuk riwayat customer. Biayanya tetap dipotong dari saldo SendWia.">
          {(x) => <Input required inputMode="tel" placeholder="0812…" value={phone} onChange={(e) => setPhone(e.target.value)} {...x} />}
        </Field>
        <div className="flex justify-end">
          <Button type="submit" tone="main" busy={send.isPending}>
            Kirim tes
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
