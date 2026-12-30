import { useMutation, useQuery } from '@tanstack/react-query'
import { RefreshCw } from 'lucide-react'
import { type ReactNode, useState } from 'react'
import { toast } from 'sonner'
import { ApiError, api } from '@/api/client'
import { useMe } from '@/api/me'
import type { WaPage } from '@/api/types/WaPage'
import type { WaTemplate } from '@/api/types/WaTemplate'
import type { WaTemplateInput } from '@/api/types/WaTemplateInput'
import { PageTitle } from '@/app/Shell'
import { kindLabel } from '@/lib/rules'
import { countVars, FIELDS, pieces } from '@/lib/template'
import { Button, Card, Chip, Confirm, cx, Dialog, Empty, ErrorBox, Field, Input, optionsOf, Select, Skeleton, Textarea } from '@/ui'

const STATUS: Record<string, [string, 'ok' | 'info' | 'bad' | 'warn']> = { APPROVED: ['Disetujui Meta', 'ok'], PENDING: ['Menunggu Meta', 'warn'], REJECTED: ['Ditolak Meta', 'bad'], PAUSED: ['Dijeda Meta', 'bad'], DISABLED: ['Dimatikan Meta', 'bad'] }
const CATEGORY: Record<string, string> = { MARKETING: 'Promosi', UTILITY: 'Info pesanan' }

export default function Templates() {
  const admin = useMe().role === 'admin'
  const [edit, setEdit] = useState<WaTemplate | 'new'>()
  const [drop, setDrop] = useState<WaTemplate>()
  const q = useQuery({ queryKey: ['templates'], queryFn: ({ signal }) => api.get<WaTemplate[]>('/wa/templates', undefined, signal) })
  const wa = useQuery({ queryKey: ['wa', {}], queryFn: ({ signal }) => api.get<WaPage>('/wa', undefined, signal) })
  const kinds = (id: number) => wa.data?.rules.filter((r) => r.template?.id === id).map((r) => kindLabel(r.kind)) ?? []
  const sync = useMutation({ mutationFn: () => api.post<WaTemplate[]>('/wa/templates/sync'), onSuccess: (r) => toast.success(`${r.length} template sudah sama dengan SendWia.`), onError: (e) => toast.error(e.message) })
  const remove = useMutation({ mutationFn: (t: WaTemplate) => api.delete(`/wa/templates/${t.id}`), onSuccess: () => toast.success('Template dihapus.'), onError: (e) => toast.error(e.message), onSettled: () => setDrop(undefined) })
  return (
    <>
      <PageTitle title="Template" note="Teks yang disetujui Meta, sama dengan yang ada di SendWia. Kapan masing-masing dikirim diatur di menu Otomasi WhatsApp.">
        {admin && (
          <>
            <Button busy={sync.isPending} onClick={() => sync.mutate()}>
              <RefreshCw size={16} className={cx(sync.isPending && 'animate-spin')} /> Ambil dari SendWia
            </Button>
            <Button tone="main" onClick={() => setEdit('new')}>
              Tambah template
            </Button>
          </>
        )}
      </PageTitle>
      {q.isError && !q.data ? (
        <ErrorBox error={q.error} retry={() => q.refetch()} />
      ) : !q.data ? (
        <Card>
          <Skeleton rows={4} />
        </Card>
      ) : q.data.length === 0 ? (
        <div data-tour="template-empty">
          <Card>
            <Empty title="Belum ada template">{admin && 'Tekan Ambil dari SendWia, atau tambahkan yang baru.'}</Empty>
          </Card>
        </div>
      ) : (
        <ul className="grid items-stretch gap-5 md:grid-cols-2 2xl:grid-cols-3">
          {q.data.map((t, i) => {
            const [label, tone] = STATUS[t.status] ?? [t.status, 'info']
            const open = t.params.filter((p) => !FIELDS[p]).length
            const used = kinds(t.id)
            return (
              <li key={t.id} data-tour={i === 0 ? 'template' : undefined} className={cx('card flex flex-col', used.length > 0 && 'outline-2 outline-brand')}>
                <div className="flex flex-wrap items-center gap-x-2 gap-y-1.5 p-4 pb-3 sm:px-5">
                  <h2 className="w-full text-[15px] [overflow-wrap:anywhere]">{t.name}</h2>
                  <Chip tone={tone}>{label}</Chip>
                  <Chip>{CATEGORY[t.category] ?? t.category}</Chip>
                  {used.length > 0 && <Chip tone="info">Dipakai: {used.join(', ')}</Chip>}
                </div>
                <div className="flex-1 px-4 sm:px-5">
                  {t.params.length > 0 && (
                    <p className="mb-1.5 text-[13px] text-muted">
                      <b className="font-semibold text-ink">Contoh.</b> Bagian yang <Filled>berwarna</Filled> berganti sesuai data tiap customer.
                    </p>
                  )}
                  <Bubble body={t.body} footer={t.footer} params={t.params} />
                  {t.params.length > 0 && <Legend params={t.params} />}
                  {t.reason && <p className="mt-2 text-[13px] text-bad">{t.reason}</p>}
                  {!t.sendable && <p className="mt-2 text-[13px] text-muted">Memakai gambar atau tombol khusus, jadi tidak bisa untuk pesan otomatis.</p>}
                  {open > 0 && <p className="mt-2 text-[13px] text-muted">{open} penanda belum dipilih isinya. Data itu mungkin tidak ada di CRM.</p>}
                </div>
                {admin && (
                  <div className="mt-4 flex flex-wrap gap-2 border-t p-3 sm:px-5">
                    <Button small onClick={() => setEdit(t)}>
                      Ubah
                    </Button>
                    {used.length === 0 && (
                      <Button small tone="bad" className="ml-auto" onClick={() => setDrop(t)}>
                        Hapus
                      </Button>
                    )}
                  </div>
                )}
              </li>
            )
          })}
        </ul>
      )}
      {edit && <Edit t={edit === 'new' ? undefined : edit} onClose={() => setEdit(undefined)} />}
      {drop && (
        <Confirm title={`Hapus ${drop.name}?`} ok="Hapus template" bad busy={remove.isPending} onOk={() => remove.mutate(drop)} onClose={() => setDrop(undefined)}>
          Template ini dihapus juga dari SendWia dan Meta, dan tidak bisa dikembalikan. Kalau ERP Seruni atau ChatGerCep memakainya, pesan otomatisnya ikut berhenti.
        </Confirm>
      )}
    </>
  )
}

/** Bagian pesan yang diisi dari data customer. */
const Filled = ({ title, children }: { title?: string; children: ReactNode }) => (
  <mark title={title} className="rounded bg-brand/15 px-0.5 py-0.5 text-brand-ink [box-decoration-break:clone]">
    {children}
  </mark>
)
/** Keterangan isi tiap penanda, di bawah contohnya. */
const Legend = ({ params }: { params: string[] }) => (
  <ul className="mt-2.5 flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-muted">
    {params.map((p, i) => (
      <li key={i}>
        <Filled>{`{{${i + 1}}}`}</Filled> {FIELDS[p]?.[0] ?? 'Belum dipilih'}
      </li>
    ))}
  </ul>
)

export const Bubble = ({ body, footer, params }: { body: string; footer?: string; params: string[] }) => (
  <div className="max-w-xl rounded-lg rounded-tl-none bg-soft px-4 py-3">
    <p className="whitespace-pre-line [overflow-wrap:anywhere]">
      {pieces(body, params).map((p, i) => {
        const text = p.field ? <Filled title={p.field}>{p.text}</Filled> : p.text
        return p.bold ? <strong key={i}>{text}</strong> : <span key={i}>{text}</span>
      })}
    </p>
    {footer && <p className="mt-1 text-[13px] text-muted">{footer}</p>}
  </div>
)

function Edit({ t, onClose }: { t?: WaTemplate; onClose: () => void }) {
  const [f, setF] = useState<WaTemplateInput>({ name: t?.name ?? '', category: t?.category ?? 'MARKETING', body: t?.body ?? '', footer: t?.footer ?? '', params: t?.params ?? [] })
  const n = countVars(f.body)
  const changed = !!t && (f.body.trim() !== t.body || f.footer.trim() !== t.footer || f.category !== t.category)
  const save = useMutation({
    mutationFn: () => {
      const input = { ...f, params: Array.from({ length: n ?? 0 }, (_, i) => f.params[i] ?? '') }
      return t ? api.put<WaTemplate>(`/wa/templates/${t.id}`, input) : api.post<WaTemplate>('/wa/templates', input)
    },
    onSuccess: (r) => (toast.success(!t || changed ? `${r.name} diajukan ke Meta. Bisa dipakai setelah disetujui.` : 'Template disimpan.'), onClose()),
  })
  const err = save.error instanceof ApiError ? save.error.fields : {}
  return (
    <Dialog title={t ? `Ubah ${t.name}` : 'Tambah template'} wide onClose={onClose}>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          save.mutate()
        }}
      >
        <div className="grid gap-4 sm:grid-cols-[1fr_12rem]">
          {!t && (
            <Field label="Nama template" error={err.name} hint="Huruf kecil, angka, dan garis bawah.">
              {(x) => <Input value={f.name} placeholder="halo_customer" autoComplete="off" maxLength={60} onChange={(e) => setF({ ...f, name: e.target.value })} {...x} />}
            </Field>
          )}
          <Field label="Kategori" error={err.category}>
            {(x) => (
              <Select value={f.category} options={optionsOf(CATEGORY)} onChange={(category) => setF({ ...f, category })} {...x} />
            )}
          </Field>
        </div>
        <Field label="Isi pesan" error={err.body ?? (n === null ? 'Penanda harus {{1}}, {{2}}, dan seterusnya tanpa ada yang terlewat.' : undefined)} hint="Tulis {{1}}, {{2}} di tempat yang isinya berbeda untuk tiap customer.">
          {(x) => <Textarea rows={5} maxLength={1024} value={f.body} onChange={(e) => setF({ ...f, body: e.target.value })} {...x} />}
        </Field>
        {!!n && (
          <fieldset className="grid gap-2">
            <legend className="mb-1 text-[13px] font-semibold">Isi setiap penanda</legend>
            {Array.from({ length: n }, (_, i) => (
              <div key={i} className="grid grid-cols-[3.5rem_1fr] items-center gap-2">
                <span className="num font-semibold">{`{{${i + 1}}}`}</span>
                <Select
                  value={f.params[i] ?? ''}
                  aria-label={`Isi {{${i + 1}}}`}
                  aria-invalid={!!err.params && !f.params[i]}
                  options={[{ value: '', label: 'Pilih isinya' }, ...Object.entries(FIELDS).map(([value, [label, ex]]) => ({ value, label: `${label} (contoh: ${ex})` }))]}
                  onChange={(v) => setF({ ...f, params: Array.from({ length: n }, (_, k) => (k === i ? v : (f.params[k] ?? ''))) })}
                />
              </div>
            ))}
            {err.params && <p className="text-[12.5px] font-medium text-bad">{err.params}</p>}
          </fieldset>
        )}
        <Field label="Teks kecil di bawah" error={err.footer} hint="Boleh kosong. Untuk promosi sebaiknya: Balas STOP untuk berhenti.">
          {(x) => <Input value={f.footer} maxLength={60} onChange={(e) => setF({ ...f, footer: e.target.value })} {...x} />}
        </Field>
        {f.body && n !== null && (
          <div>
            <p className="mb-1.5 text-[13px] font-semibold">Contoh hasilnya</p>
            <Bubble body={f.body} footer={f.footer} params={Array.from({ length: n }, (_, i) => f.params[i] ?? '')} />
          </div>
        )}
        {changed && <p className="rounded-lg bg-(--warn-soft) px-3.5 py-2.5 text-[13.5px] text-warn">Meta mengunci teks yang sudah diajukan. Perubahan ini diajukan sebagai versi baru, dan versi lama tetap ada sampai Anda menghapusnya.</p>}
        {save.isError && Object.keys(err).length === 0 && (
          <p role="alert" className="font-medium text-bad">
            {save.error.message}
          </p>
        )}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>Kembali</Button>
          <Button type="submit" tone="main" busy={save.isPending} disabled={n === null}>
            {!t || changed ? 'Ajukan ke Meta' : 'Simpan'}
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
