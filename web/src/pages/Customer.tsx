import { useMutation, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { MessagesSquare } from 'lucide-react'
import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { ApiError, api } from '@/api/client'
import type { CustomerDetail } from '@/api/types/CustomerDetail'
import type { CustomerInput } from '@/api/types/CustomerInput'
import type { CustomerProfile } from '@/api/types/CustomerProfile'
import { PageTitle } from '@/app/Shell'
import { angka, CHANNEL, contact, rp, tgl, tglJam } from '@/lib/format'
import { customerRoute } from '@/router'
import { Button, Card, Chip, cx, Empty, ErrorBox, Field, Input, Skeleton, Textarea, ContactButton, WaChip } from '@/ui'

export default function Customer() {
  const { id } = customerRoute.useParams()
  const q = useQuery({ queryKey: ['customers', id], queryFn: ({ signal }) => api.get<CustomerDetail>(`/customers/${id}`, undefined, signal) })
  if (q.isError && !q.data) return <ErrorBox error={q.error} retry={() => q.refetch()} />
  if (!q.data) return <Skeleton />
  const { profile: p, orders, orders_total, favourites } = q.data
  return (
    <>
      <Link to="/customer" className="link mb-3 inline-block text-[13.5px]">
        Semua customer
      </Link>
      <PageTitle title={p.name} note={[contact(p), p.city].filter(Boolean).join(', ')}>
        {p.chat_id && (
          <Link to="/chat" search={{ id: p.chat_id }} className="btn btn-sm">
            <MessagesSquare size={15} /> Buka chat
          </Link>
        )}
        {p.opted_out ? <Chip tone="bad">Jangan dihubungi</Chip> : <ContactButton c={p} full />}
      </PageTitle>
      <div className="grid items-start gap-5 xl:grid-cols-[1.6fr_1fr]">
        <div className="grid gap-5">
          <section className="card grid grid-cols-1 divide-y sm:grid-cols-3 sm:divide-x sm:divide-y-0">
            {(
              [
                ['Total belanja', rp(p.total_spent), `${angka(p.orders_count)} pesanan`],
                ['Terakhir beli', tgl(p.last_order_at), p.first_order_at ? `Pertama ${tgl(p.first_order_at)}` : 'Belum ada pesanan di data'],
                ['Pertama dari', CHANNEL[p.channel] ?? p.channel, 'Sumber pesanan pertama'],
              ] as const
            ).map(([k, v, n]) => (
              <div key={k} className="p-4 sm:p-5">
                <h2 className="text-[13.5px] font-semibold text-muted">{k}</h2>
                <p className="num text-[20px] leading-snug font-bold">{v}</p>
                <p className="text-[13px] text-muted">{n}</p>
              </div>
            ))}
          </section>
          <Card title="Riwayat pesanan" note={orders_total > orders.length ? `${orders.length} terbaru dari ${angka(orders_total)}` : undefined}>
            {orders.length === 0 ? (
              <Empty title="Belum ada pesanan">Berkas yang diimpor hanya berisi data kontaknya.</Empty>
            ) : (
              <ul>
                {orders.map((o) => (
                  <li key={o.id} className="flex items-start gap-4 border-t px-4 py-3 sm:px-5">
                    <div className="min-w-0 flex-1">
                      <span className="line-clamp-2 font-semibold">{o.summary || 'Tanpa keterangan barang'}</span>
                      <span className="block truncate text-[13px] text-muted">
                        {tgl(o.ordered_at)}, {CHANNEL[o.channel] ?? o.channel}
                        {!o.order_no.startsWith('AUTO-') && `, ${o.order_no}`}
                        {o.tracking && `, resi ${o.tracking}`}
                      </span>
                    </div>
                    <div className="num text-right font-semibold">
                      <span className={cx(o.cancelled && 'text-muted', o.cancelled && o.status !== 'unpaid' && 'line-through')}>{rp(o.total)}</span>
                      {o.cancelled && (
                        <span className="mt-0.5 block">
                          <Chip tone={o.status === 'unpaid' ? 'warn' : 'bad'}>{o.status === 'unpaid' ? 'Belum bayar' : o.status === 'refund' ? 'Dikembalikan' : 'Batal'}</Chip>
                        </span>
                      )}
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </Card>
        </div>
        <div className="grid gap-5">
          <Card title="Pesan otomatis terakhir" action={<WaChip status={p.wa_status} />}>
            <div className="border-t px-4 py-4 text-[14px] sm:px-5">
              {p.wa_body ? <p className="rounded-lg rounded-tl-none bg-soft px-3.5 py-2.5 whitespace-pre-line">{p.wa_body}</p> : <p className="text-muted">{p.wa_status ? 'Isi pesan dibuat saat dikirim.' : p.phone ? 'Belum ada. Sistem mengirimnya sendiri saat keadaan pesanannya cocok.' : p.username ? 'Shopee menyensor nomor HP customer ini, jadi WhatsApp tidak bisa dikirim. Hubungi lewat Shopee.' : `TikTok menyensor nomor HP customer ini, jadi WhatsApp tidak bisa dikirim. ${p.shop_chat_id ? 'Hubungi lewat chat TikTok.' : 'Ia belum pernah chat ke toko.'}`}</p>}
              {p.wa_error && <p className="mt-2 text-[13.5px] text-bad">{p.wa_error}</p>}
              {p.wa_body && p.wa_at && <p className="mt-2 text-[13px] text-muted">{tglJam(p.wa_at)}. Balasannya ditangani ChatGerCep.</p>}
            </div>
          </Card>
          <Edit key={p.id} p={p} />
          {favourites.length > 0 && (
            <Card title="Sering dibeli">
              <ul>
                {favourites.map((f) => (
                  <li key={f.name} className="flex justify-between gap-4 border-t px-4 py-2.5 sm:px-5">
                    <span className="line-clamp-2">{f.name}</span>
                    <span className="num shrink-0 font-semibold">{angka(f.qty)} pcs</span>
                  </li>
                ))}
              </ul>
            </Card>
          )}
        </div>
      </div>
    </>
  )
}

function Edit({ p }: { p: CustomerProfile }) {
  // Hanya perubahan pengguna yang disimpan di sini dan dikirim, jadi perubahan orang lain pada customer yang sama tidak tertimpa.
  const [edit, setF] = useState<CustomerInput>({})
  const f = { name: p.name, note: p.note, opted_out: p.opted_out, ...edit }
  const save = useMutation({ mutationFn: () => api.put(`/customers/${p.id}`, edit), onSuccess: () => toast.success('Data customer disimpan.'), onError: (e) => !(e instanceof ApiError && Object.keys(e.fields).length) && toast.error(e.message) })
  const err = save.error instanceof ApiError ? save.error.fields : {}
  // Isian yang sudah sama dengan data tersimpan tidak perlu dikirim.
  useEffect(() => setF((e) => ({ ...(e.name !== undefined && e.name !== p.name && { name: e.name }), ...(e.note !== undefined && e.note !== p.note && { note: e.note }), ...(e.opted_out !== undefined && e.opted_out !== p.opted_out && { opted_out: e.opted_out }) })), [p])
  const same = f.name === p.name && f.note === p.note && f.opted_out === p.opted_out
  return (
    <Card title="Data customer">
      <form
        className="grid gap-4 border-t p-4 sm:p-5"
        onSubmit={(e) => {
          e.preventDefault()
          save.mutate()
        }}
      >
        <Field label="Nama" error={err.name}>{(x) => <Input value={f.name} maxLength={120} onChange={(e) => setF({ ...edit, name: e.target.value })} {...x} />}</Field>
        <Field label="Catatan" error={err.note}>{(x) => <Textarea rows={3} maxLength={2000} placeholder="Misalnya jenis kulit atau permintaan khusus" value={f.note} onChange={(e) => setF({ ...edit, note: e.target.value })} {...x} />}</Field>
        <label className="flex items-start gap-2.5">
          <input type="checkbox" className="mt-1 size-4 accent-(--brand)" checked={f.opted_out} onChange={(e) => setF({ ...edit, opted_out: e.target.checked })} />
          <span>
            <span className="font-semibold">Jangan hubungi customer ini</span>
            <span className="block text-[13px] text-muted">Pesan yang masih menunggu tidak akan dikirim.</span>
          </span>
        </label>
        {p.address && <p className="text-[13.5px] text-muted">Alamat: {p.address}</p>}
        <Button type="submit" disabled={same} busy={save.isPending} className="justify-self-start">
          Simpan
        </Button>
      </form>
    </Card>
  )
}
