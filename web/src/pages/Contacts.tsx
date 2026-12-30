import { keepPreviousData, useInfiniteQuery, useMutation } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, FileUp, Smartphone, Trash2, UserPlus } from 'lucide-react'
import { useRef, useState } from 'react'
import { toast } from 'sonner'
import { ApiError, api } from '@/api/client'
import { useMe } from '@/api/me'
import type { ContactInput } from '@/api/types/ContactInput'
import type { ContactPage } from '@/api/types/ContactPage'
import type { ContactRow } from '@/api/types/ContactRow'
import type { ContactsPulled } from '@/api/types/ContactsPulled'
import type { ContactsSaved } from '@/api/types/ContactsSaved'
import { PageTitle } from '@/app/Shell'
import { angka } from '@/lib/format'
import { contactsRoute } from '@/router'
import { Button, Card, Confirm, cx, Dialog, Empty, ErrorBox, Field, Input, Select, Skeleton, Switch } from '@/ui'
import { Search } from '@/ui/Search'

export const RULE: Record<string, string> = { default: 'Ikut aturan umum', always: 'Selalu dibalas AI', never: 'Jangan dibalas AI' }
const TABS: [string | undefined, string, keyof ContactPage][] = [
  [undefined, 'Semua', 'all'],
  ['default', 'Ikut aturan umum', 'default'],
  ['always', 'Selalu dibalas', 'always'],
  ['never', 'Jangan dibalas', 'never'],
]
/** Paling banyak sekali kirim (src/contacts.rs). Berkas yang lebih besar dikirim bertahap. */
const BATCH = 2000
export const saveContacts = async (contacts: ContactInput[]) => {
  const total = { saved: 0, skipped: 0 }
  for (let i = 0; i < contacts.length; i += BATCH) {
    const r = await api.put<ContactsSaved>('/contacts', { contacts: contacts.slice(i, i + BATCH) })
    total.saved += r.saved
    total.skipped += r.skipped
  }
  return total
}
const nice = (phone: string) => `+${phone.replace(/^(62)(\d{3})(\d{4})(\d+)$/, '$1 $2-$3-$4')}`

export default function Contacts() {
  const s = contactsRoute.useSearch()
  const go = contactsRoute.useNavigate()
  const admin = useMe().role === 'admin'
  const [open, setOpen] = useState<'add' | 'pull' | ContactRow>()
  const file = useRef<HTMLInputElement>(null)
  const q = useInfiniteQuery({
    queryKey: ['contacts', s.q, s.rule],
    queryFn: ({ signal, pageParam }) => api.get<ContactPage>('/contacts', { q: s.q, rule: s.rule, offset: pageParam }, signal),
    initialPageParam: 0,
    getNextPageParam: (p) => p.next,
    placeholderData: keepPreviousData,
  })
  const save = useMutation({ mutationFn: saveContacts, onError: (e) => toast.error(e.message) })
  const flip = useMutation({
    mutationFn: (silent: boolean) => api.put('/contacts/switch', { silent }),
    onSuccess: (_, silent) => toast.success(silent ? 'AI tidak lagi membalas kontak tersimpan.' : 'AI membalas kontak tersimpan lagi.'),
    onError: (e) => toast.error(e.message),
  })
  const remove = useMutation({ mutationFn: (phone: string) => api.post('/contacts/delete', { phones: [phone] }), onSuccess: () => (toast.success('Kontak dihapus.'), setOpen(undefined)), onError: (e) => toast.error(e.message) })
  const pull = useMutation({
    mutationFn: () => api.post<ContactsPulled>('/contacts/pull'),
    onSuccess: (r) => (toast.success(r.count ? `${angka(r.count)} kontak diambil dari HP.` : 'WhatsApp di HP itu tidak mengirim kontak apa pun.'), setOpen(undefined)),
    onError: (e) => toast.error(e.message),
  })
  const read = async (f?: File) => {
    if (!f) return
    const { readCards } = await import('@/lib/vcard')
    const found = readCards(await f.text())
    if (!found.length) return toast.error('Berkas ini tidak berisi kontak. Ekspor dulu kontak dari HP sebagai berkas .vcf.')
    save.mutate(found, { onSuccess: (r) => toast.success(`${angka(r.saved)} kontak disimpan.${r.skipped ? ` ${angka(r.skipped)} dilewati karena bukan nomor WhatsApp.` : ''}`) })
  }
  const d = q.data?.pages[0]
  const rows = q.data?.pages.flatMap((p) => p.rows) ?? []
  const set = (r: ContactRow, rule: string) => save.mutate([{ phone: r.phone, name: r.name || undefined, rule }])
  const busy = (r: ContactRow) => save.isPending && !!save.variables?.some((v) => v.phone === r.phone)

  return (
    <>
      <PageTitle title="Kontak" note="Tentukan siapa yang dijawab AI dan siapa yang Anda balas sendiri. Nomor yang tidak tersimpan selalu dijawab AI.">
        <Link to="/chat" className="btn">
          <ArrowLeft size={16} /> Chat
        </Link>
        <Button tone="main" disabled={!d?.connected} onClick={() => setOpen('add')}>
          <UserPlus size={16} /> Tambah kontak
        </Button>
      </PageTitle>
      {q.isError && !d ? (
        <ErrorBox error={q.error} retry={() => q.refetch()} />
      ) : !d ? (
        <Card>
          <Skeleton />
        </Card>
      ) : !d.connected ? (
        <Card>
          <Empty title="Belum tersambung ke ChatGerCep">Kunci ChatGerCep belum dipasang di server.</Empty>
        </Card>
      ) : (
        <div className="grid gap-4">
          <Card>
            <div className="flex items-center gap-4 px-4 py-4 sm:px-5">
              <div className="min-w-0 flex-1">
                <h2 className="text-[15px]">AI tidak membalas kontak tersimpan</h2>
                <p className="mt-0.5 text-[13px] text-muted">
                  {d.silent ? 'Kontak yang ikut aturan umum Anda balas sendiri.' : 'Kontak yang ikut aturan umum masih dijawab AI.'} Yang aturannya dipilih sendiri tidak terpengaruh.
                </p>
              </div>
              <Switch on={d.silent} label="AI tidak membalas kontak tersimpan" busy={!admin || flip.isPending} onChange={(on) => flip.mutate(on)} />
            </div>
          </Card>
          {d.suggestions.length > 0 && (
            <Card
              title="Sepertinya bukan pembeli"
              note="Menurut AI, isi chat mereka urusan kerja atau pribadi. Pilih yang tidak perlu dibalas AI."
              action={
                <Button small busy={save.isPending} onClick={() => save.mutate(d.suggestions.map((r) => ({ phone: r.phone, name: r.name || undefined, rule: 'never' })), { onSuccess: (r) => toast.success(`AI tidak lagi membalas ${angka(r.saved)} nomor ini.`) })}>
                  Jangan balas semua
                </Button>
              }
            >
              <ul className="max-h-80 overflow-y-auto border-t">
                {d.suggestions.map((r) => (
                  <li key={r.phone} className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b px-4 py-2.5 last:border-b-0 sm:px-5">
                    <Who r={r} />
                    <span className="flex gap-2">
                      <Button small busy={busy(r)} onClick={() => set(r, 'never')}>
                        Jangan dibalas
                      </Button>
                      <Button small busy={busy(r)} onClick={() => set(r, 'always')}>
                        Tetap dibalas
                      </Button>
                    </span>
                  </li>
                ))}
              </ul>
            </Card>
          )}
          <Card>
            <div className="flex flex-wrap items-center gap-3 px-4 pt-4 pb-3 sm:px-5">
              <Search value={s.q} label="Cari nama atau nomor" onChange={(v) => go({ search: { ...s, q: v }, replace: true })} />
              <span className="flex flex-wrap gap-2 sm:ml-auto">
                <Button small busy={save.isPending && save.variables!.length > 1} onClick={() => file.current?.click()}>
                  <FileUp size={15} /> Impor berkas kontak
                </Button>
                {admin && d.source && (
                  <Button small onClick={() => setOpen('pull')}>
                    <Smartphone size={15} /> Ambil dari HP
                  </Button>
                )}
                <input ref={file} type="file" accept=".vcf,text/vcard,text/x-vcard" className="hidden" aria-label="Berkas kontak" onChange={(e) => (void read(e.target.files?.[0]), (e.target.value = ''))} />
              </span>
            </div>
            <nav aria-label="Saring aturan" className="flex gap-1 overflow-x-auto px-3 pb-3 sm:px-4">
              {TABS.map(([rule, label, count]) => (
                <Link key={label} to="/chat/kontak" search={{ ...s, rule: rule as typeof s.rule }} className="tab" data-on={s.rule === rule} aria-current={s.rule === rule ? 'page' : undefined}>
                  {label} <span>{angka(d[count] as number)}</span>
                </Link>
              ))}
            </nav>
            {rows.length === 0 ? (
              s.q || s.rule ? (
                <Empty title="Tidak ada yang cocok" />
              ) : (
                <Empty title="Belum ada kontak">Tambahkan satu per satu, dari tombol Aturan AI di sebuah chat, atau impor berkas kontak (.vcf) dari HP.</Empty>
              )
            ) : (
              <ul className={cx('border-t', q.isPlaceholderData && 'opacity-60')}>
                {rows.map((r) => (
                  <li key={r.phone} className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b px-4 py-2.5 last:border-b-0 sm:px-5">
                    <Who r={r} />
                    <span className="flex items-center gap-1 max-sm:w-full">
                      <Select aria-label={`Aturan AI untuk ${r.name || nice(r.phone)}`} className="w-auto max-sm:flex-1" value={r.rule} disabled={busy(r)} onChange={(e) => set(r, e.target.value)}>
                        {Object.entries(RULE).map(([k, v]) => (
                          <option key={k} value={k}>
                            {v}
                          </option>
                        ))}
                      </Select>
                      <button type="button" aria-label={`Hapus ${r.name || nice(r.phone)}`} title="Hapus" onClick={() => setOpen(r)} className="grid size-10 place-items-center rounded-lg text-muted hover:bg-soft hover:text-bad">
                        <Trash2 size={16} />
                      </button>
                    </span>
                  </li>
                ))}
              </ul>
            )}
            {q.hasNextPage && (
              <div className="border-t p-3 text-center">
                <Button small busy={q.isFetchingNextPage} onClick={() => q.fetchNextPage()}>
                  Tampilkan lebih banyak
                </Button>
              </div>
            )}
          </Card>
        </div>
      )}
      {open === 'add' && <ContactForm onClose={() => setOpen(undefined)} />}
      {open === 'pull' && (
        <Confirm title={`Ambil kontak dari HP ${d?.source}?`} ok="Ambil kontak" busy={pull.isPending} onOk={() => pull.mutate()} onClose={() => setOpen(undefined)}>
          Nama dan nomor yang tersimpan di HP itu disalin ke sini dengan aturan "Ikut aturan umum".
          {d?.silent && <b className="mt-2 block text-ink">Aturan umum sedang menyala, jadi AI langsung berhenti membalas mereka, termasuk pembeli yang nomornya tersimpan di HP itu.</b>}
        </Confirm>
      )}
      {typeof open === 'object' && (
        <Confirm title={`Hapus ${open.name || nice(open.phone)}?`} ok="Hapus kontak" bad busy={remove.isPending} onOk={() => remove.mutate(open.phone)} onClose={() => setOpen(undefined)}>
          Riwayat chatnya tetap ada. AI akan menjawab nomor ini lagi seperti nomor baru.
        </Confirm>
      )}
    </>
  )
}

function Who({ r }: { r: ContactRow }) {
  const name = <span className="block truncate font-semibold">{r.name || nice(r.phone)}</span>
  return (
    <div className="min-w-40 flex-1">
      {r.chat_id ? (
        <Link to="/chat" search={{ id: r.chat_id }} className="hover:underline">
          {name}
        </Link>
      ) : (
        name
      )}
      {r.name && <span className="num block truncate text-[13px] text-muted">{nice(r.phone)}</span>}
    </div>
  )
}

const HELP: Record<string, string> = {
  default: 'Dijawab atau tidak mengikuti sakelar di halaman Kontak.',
  always: 'AI tetap menjawab walau nomornya tersimpan.',
  never: 'Hanya Anda yang membalas. Pesannya tetap masuk ke Chat.',
}
/** Nama dan aturan AI satu orang. `phone` terisi = dibuka dari sebuah chat, jadi nomornya tidak bisa diubah. */
export function ContactForm({ phone, name, rule, onClose }: { phone?: string; name?: string; rule?: string | null; onClose: () => void }) {
  const [f, setF] = useState({ phone: phone ?? '', name: name ?? '', rule: rule ?? 'never' })
  const save = useMutation({ mutationFn: () => saveContacts([f]), onSuccess: () => (toast.success(f.rule === 'never' ? 'AI tidak lagi membalas nomor ini.' : f.rule === 'always' ? 'AI selalu membalas nomor ini.' : 'Kontak disimpan.'), onClose()) })
  const err = save.error instanceof ApiError ? save.error.fields : {}
  return (
    <Dialog title={phone ? 'Aturan AI untuk orang ini' : 'Tambah kontak'} onClose={onClose}>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          save.mutate()
        }}
      >
        <Field label="Nama">{(x) => <Input maxLength={120} value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} {...x} />}</Field>
        {phone ? (
          <p className="num -mt-2 text-[13px] text-muted">{nice(phone)}</p>
        ) : (
          <Field label="Nomor WhatsApp" error={err.phone}>
            {(x) => <Input type="tel" inputMode="tel" required placeholder="0812 3456 7890" value={f.phone} onChange={(e) => setF({ ...f, phone: e.target.value })} {...x} />}
          </Field>
        )}
        <fieldset className="grid gap-2">
          <legend className="mb-1 text-[13px] font-semibold">Balasan AI</legend>
          {(['never', 'always', 'default'] as const).map((k) => (
            <label key={k} className={cx('flex cursor-pointer items-start gap-2.5 rounded-lg border p-3', f.rule === k && 'border-brand bg-soft')}>
              <input type="radio" name="rule" className="mt-0.5 size-4 accent-(--brand)" checked={f.rule === k} onChange={() => setF({ ...f, rule: k })} />
              <span>
                <span className="block font-semibold">{RULE[k]}</span>
                <span className="block text-[13px] text-muted">{HELP[k]}</span>
              </span>
            </label>
          ))}
        </fieldset>
        {save.isError && !err.phone && (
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
