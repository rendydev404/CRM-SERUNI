import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, Bot, Pencil, Plus, SendHorizontal, Trash2, UserRound } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { ApiError, api } from '@/api/client'
import { useMe } from '@/api/me'
import type { AiChannel } from '@/api/types/AiChannel'
import type { AiKnowledge } from '@/api/types/AiKnowledge'
import type { AiNote } from '@/api/types/AiNote'
import type { AiTestResult } from '@/api/types/AiTestResult'
import type { AiWhatsapp } from '@/api/types/AiWhatsapp'
import { PageTitle } from '@/app/Shell'
import { angka, isoDate, jam, tgl, today } from '@/lib/format'
import { Button, Card, Chip, Confirm, Dialog, Empty, ErrorBox, Field, Input, optionsOf, Select, Skeleton, Textarea } from '@/ui'
import { BrandLogo, CHANNEL, type Channel } from '@/ui/brands'

const MODE: Record<string, string> = { off: 'Mati', draft: 'Siapkan draf saja', auto: 'Balas otomatis' }
const HINT: Record<string, string> = {
  off: 'AI tidak membaca chat. Tim membalas sendiri.',
  draft: 'AI menulis usulan di tiap chat. Tidak ada yang terkirim sebelum tim menekan Kirim.',
  auto: 'AI membalas langsung. Komplain, foto, urusan pesanan, dan yang ia tidak yakin dioper ke tim.',
}

/** Di mana sebuah aturan dipakai. */
const SCOPE: Record<string, string> = { all: 'Semua chat', shop: 'Shopee dan TikTok saja', wa: 'WhatsApp saja' }

export default function AiKnowledgePage() {
  const admin = useMe().role === 'admin'
  const [open, setOpen] = useState<'new' | AiNote>()
  const q = useQuery({ queryKey: ['ai'], queryFn: ({ signal }) => api.get<AiKnowledge>('/ai', undefined, signal) })
  const d = q.data
  return (
    <>
      <PageTitle title="Pengetahuan AI" note="Yang diketahui AI saat membalas pembeli. Produk, harga, diskon, dan stok mengikuti toko dengan sendirinya. Yang perlu ditulis tim hanya aturan toko di bawah.">
        <Link to="/chat" className="btn">
          <ArrowLeft size={16} /> Chat
        </Link>
      </PageTitle>
      {q.isError && !d ? (
        <ErrorBox error={q.error} retry={() => q.refetch()} />
      ) : !d ? (
        <Card>
          <Skeleton />
        </Card>
      ) : (
        <div className="grid gap-4">
          {!d.ready && (
            <p role="alert" className="rounded-xl bg-(--warn-soft) px-4 py-3 text-[13.5px] text-warn">
              Kunci 9Router belum dipasang di server, jadi AI belum bisa menjawab.
            </p>
          )}
          <div className="grid items-start gap-4 lg:grid-cols-2 xl:grid-cols-3">
            <WaCard w={d.wa} />
            {d.channels.map((c) => (
              <ChannelCard key={c.channel} c={c} can={admin && d.ready} />
            ))}
          </div>
          <Try ready={d.ready} wa={d.wa.connected && d.wa.products > 0} />
          <Card
            title="Aturan toko"
            note="Dipakai AI untuk yang tidak ada di deskripsi produk, misalnya promo, harga khusus WhatsApp, dan undian. Perubahan langsung berlaku."
            action={
              admin && (
                <Button small onClick={() => setOpen('new')}>
                  <Plus size={15} /> Tambah
                </Button>
              )
            }
          >
            {d.notes.length === 0 ? (
              <Empty title="Belum ada aturan">Tulis misalnya jam kirim, cara tukar barang, atau produk yang tidak boleh untuk ibu hamil.</Empty>
            ) : (
              <ul className="border-t">
                {d.notes.map((n) => (
                  <li key={n.id} className="border-b px-4 py-3.5 last:border-b-0 sm:px-5">
                    <div className="flex items-start gap-3">
                      <div className="min-w-0 flex-1">
                        <h3 className="flex flex-wrap items-center gap-2 text-[14.5px] font-semibold">
                          {n.topic} {n.scope !== 'all' && <Chip>{SCOPE[n.scope]}</Chip>}
                        </h3>
                        <p className="mt-1 max-w-[80ch] whitespace-pre-line text-[13.5px] text-muted">{n.body}</p>
                      </div>
                      {admin && (
                        <Button small aria-label={`Ubah ${n.topic}`} onClick={() => setOpen(n)}>
                          <Pencil size={14} /> Ubah
                        </Button>
                      )}
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </Card>
        </div>
      )}
      {open && <NoteForm note={open === 'new' ? undefined : open} onClose={() => setOpen(undefined)} />}
    </>
  )
}

const synced = (at: string | null) => (at ? `Terakhir disamakan ${isoDate(at) === today() ? 'hari ini' : tgl(isoDate(at))} pukul ${jam(at)}.` : '')
const Facts = ({ facts }: { facts: [string, number, string?][] }) => (
  <dl className="mt-4 grid grid-cols-2 gap-px border-t bg-(--line)">
    {facts.map(([label, n, more]) => (
      <div key={label} className="bg-card px-4 py-3 last:odd:col-span-2 sm:px-5">
        <dt className="text-[12.5px] text-muted">{label}</dt>
        <dd className="num mt-0.5 text-[19px] font-bold">{angka(n)}</dd>
        {more && <dd className="text-[12.5px] text-muted">{more}</dd>}
      </div>
    ))}
  </dl>
)

/** WhatsApp dijawab ChatGerCep. Pengetahuannya disalurkan dari sini, dan sakelarnya ada di halaman Chat. */
function WaCard({ w }: { w: AiWhatsapp }) {
  return (
    <Card>
      <div className="flex min-h-13 flex-wrap items-center gap-3 px-4 pt-4 sm:px-5">
        <BrandLogo channel="whatsapp" size={26} />
        <h2 className="flex-1 text-[16px]">{CHANNEL.whatsapp}</h2>
        <Link to="/chat" className="btn btn-sm">
          {w.on ? 'AI menyala' : 'AI mati'}
        </Link>
      </div>
      <p className="px-4 pt-2 text-[13px] text-muted sm:px-5">Produk, harga, dan diskon mengikuti Shopee dengan sendirinya. Gaya bahasanya dipelajari dari balasan admin di WhatsApp.</p>
      {!w.connected && <p className="mx-4 mt-3 rounded-lg bg-(--warn-soft) px-3 py-2 text-[13px] text-warn sm:mx-5">Kunci ChatGerCep belum dipasang di server.</p>}
      {w.problem && <p className="mx-4 mt-3 rounded-lg bg-(--warn-soft) px-3 py-2 text-[13px] text-warn sm:mx-5">Pengetahuannya belum bisa disamakan. {w.problem}</p>}
      <Facts
        facts={[
          ['Produk dikenal', w.products],
          ['Aturan toko', w.notes],
          ['Jawaban admin dipelajari', w.learned],
        ]}
      />
      <p className="border-t px-4 py-2.5 text-[12.5px] text-muted sm:px-5">{synced(w.synced_at) || 'Belum pernah disamakan.'}</p>
    </Card>
  )
}

function ChannelCard({ c, can }: { c: AiChannel; can: boolean }) {
  const [ask, setAsk] = useState(false)
  const client = useQueryClient()
  const name = CHANNEL[c.channel as Channel]
  const m = useMutation({
    mutationFn: (mode: string) => api.put('/ai/mode', { channel: c.channel, mode }),
    onSuccess: (_, mode) => {
      toast.success(mode === 'auto' ? `AI mulai membalas chat ${name} yang baru masuk.` : mode === 'draft' ? `AI menyiapkan draf untuk chat ${name}.` : `AI di ${name} dimatikan.`)
      setAsk(false)
      return client.invalidateQueries({ queryKey: ['ai'] })
    },
    onError: (e) => toast.error(e.message),
  })
  const facts: [string, number, string?][] = [
    ['Produk dikenal', c.products, c.no_description ? `${angka(c.no_description)} tanpa deskripsi` : undefined],
    ['Sedang habis', c.sold_out],
    ['Dibalas AI, 7 hari', c.sent, c.drafts ? `${angka(c.drafts)} draf` : undefined],
    ['Dioper ke tim, 7 hari', c.handoffs],
  ]
  return (
    <Card>
      <div className="flex flex-wrap items-center gap-3 px-4 pt-4 sm:px-5">
        <BrandLogo channel={c.channel as Channel} size={26} />
        <h2 className="flex-1 text-[16px]">{name}</h2>
        <Select aria-label={`AI di ${name}`} className="w-48 max-sm:w-full" value={c.mode} disabled={!can || m.isPending} options={optionsOf(MODE)} onChange={(v) => (v === 'auto' ? setAsk(true) : m.mutate(v))} />
      </div>
      <p className="px-4 pt-2 text-[13px] text-muted sm:px-5">{HINT[c.mode]}</p>
      {c.problem && <p className="mx-4 mt-3 rounded-lg bg-(--warn-soft) px-3 py-2 text-[13px] text-warn sm:mx-5">{c.problem}</p>}
      <Facts facts={facts} />
      <p className="border-t px-4 py-2.5 text-[12.5px] text-muted sm:px-5">{synced(c.synced_at) || 'Produk belum pernah diambil.'}</p>
      {ask && (
        <Confirm title={`Nyalakan balasan otomatis di ${name}?`} ok="Nyalakan" busy={m.isPending} onOk={() => m.mutate('auto')} onClose={() => setAsk(false)}>
          AI langsung mengirim balasan ke pembeli sungguhan untuk chat yang masuk mulai sekarang. Chat lama tidak ikut dibalas, dan tim bisa mengambil alih kapan saja.
        </Confirm>
      )}
    </Card>
  )
}

const TRY = ['Retinol aman buat ibu hamil?', 'Urutan pakai paket glowing gimana?', 'Day cream berapa harganya?']
function Try({ ready, wa }: { ready: boolean; wa: boolean }) {
  const [channel, setChannel] = useState<'shopee' | 'whatsapp'>('shopee')
  const [text, setText] = useState('')
  const [asked, setAsked] = useState('')
  const m = useMutation({ mutationFn: (question: string) => api.post<AiTestResult>('/ai/test', { channel, question }), onError: (e) => toast.error(e.message) })
  const ask = (t: string) => {
    const v = t.trim()
    if (v.length < 2 || m.isPending) return
    setAsked(v)
    setText('')
    m.mutate(v)
  }
  const r = m.data
  return (
    <Card
      title="Coba tanya"
      note="Dijawab lewat jalur yang sama dengan chat sungguhan, tetapi tidak dikirim ke siapa pun."
      action={
        wa && (
          <Select
            aria-label="Coba sebagai"
            className="w-44"
            value={channel}
            options={optionsOf({ shopee: 'Chat Shopee', whatsapp: 'Chat WhatsApp' })}
            onChange={(v) => {
              setChannel(v as typeof channel)
              setAsked('')
              m.reset()
            }}
          />
        )
      }
    >
      <div className="grid gap-3 border-t bg-(--strip) px-4 py-4 sm:px-5" aria-live="polite">
        {!asked ? (
          <div className="flex flex-wrap gap-2">
            {TRY.map((t) => (
              <Button key={t} small disabled={!ready} onClick={() => ask(t)}>
                {t}
              </Button>
            ))}
          </div>
        ) : (
          <>
            <p className="max-w-[85%] justify-self-start rounded-xl rounded-bl-sm bg-card px-3.5 py-2 sm:max-w-[60%]">{asked}</p>
            {m.isPending ? (
              <p className="justify-self-end text-[13px] text-muted">AI sedang menyusun dan memeriksa jawabannya…</p>
            ) : (
              r && (
                <div className="max-w-[85%] justify-self-end sm:max-w-[60%]">
                  <p className="mb-1 flex items-center justify-end gap-1.5 text-[12px] font-semibold text-muted">
                    {r.outcome === 'reply' ? <Bot size={14} /> : <UserRound size={14} />} {r.outcome === 'reply' ? 'AI Seruni' : r.outcome === 'human' ? 'Dioper ke tim' : 'Tidak perlu dibalas'}
                  </p>
                  {r.text && <p className="whitespace-pre-line rounded-xl rounded-br-sm bg-soft px-3.5 py-2">{r.text}</p>}
                  <p className="mt-1.5 flex flex-wrap items-center justify-end gap-1.5 text-[12px] text-muted">
                    {r.products.map((p) => (
                      <Chip key={p}>{p}</Chip>
                    ))}
                    {(r.ms / 1000).toLocaleString('id-ID', { maximumFractionDigits: 1 })} detik
                  </p>
                </div>
              )
            )}
          </>
        )}
      </div>
      <form
        className="flex items-end gap-2 border-t p-3 sm:px-5"
        onSubmit={(e) => {
          e.preventDefault()
          ask(text)
        }}
      >
        <Input aria-label="Pertanyaan pembeli" placeholder="Tulis pertanyaan seperti pembeli" maxLength={1000} value={text} disabled={!ready} onChange={(e) => setText(e.target.value)} />
        <Button type="submit" tone="main" className="h-11" disabled={!ready || text.trim().length < 2} busy={m.isPending}>
          <SendHorizontal size={17} /> Tanya
        </Button>
      </form>
    </Card>
  )
}

function NoteForm({ note, onClose }: { note?: AiNote; onClose: () => void }) {
  const client = useQueryClient()
  const [topic, setTopic] = useState(note?.topic ?? '')
  const [body, setBody] = useState(note?.body ?? '')
  const [scope, setScope] = useState(note?.scope ?? 'all')
  const [drop, setDrop] = useState(false)
  const done = (text: string) => () => {
    toast.success(text)
    onClose()
    return client.invalidateQueries({ queryKey: ['ai'] })
  }
  const save = useMutation({ mutationFn: () => (note ? api.put(`/ai/notes/${note.id}`, { topic, body, scope }) : api.post('/ai/notes', { topic, body, scope })), onSuccess: done('Aturan disimpan. AI memakainya mulai balasan berikutnya.'), onError: (e) => !(e instanceof ApiError && Object.keys(e.fields).length) && toast.error(e.message) })
  const remove = useMutation({ mutationFn: () => api.delete(`/ai/notes/${note!.id}`), onSuccess: done('Aturan dihapus.'), onError: (e) => toast.error(e.message) })
  const errors = save.error instanceof ApiError ? save.error.fields : undefined
  if (drop)
    return (
      <Confirm title={`Hapus "${note!.topic}"?`} ok="Hapus" bad busy={remove.isPending} onOk={() => remove.mutate()} onClose={() => setDrop(false)}>
        AI tidak lagi tahu aturan ini, jadi pertanyaan tentangnya akan dioper ke tim.
      </Confirm>
    )
  return (
    <Dialog title={note ? 'Ubah aturan' : 'Tambah aturan'} wide onClose={onClose}>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          save.mutate()
        }}
      >
        <Field label="Judul" error={errors?.topic}>
          {(p) => <Input {...p} value={topic} maxLength={80} placeholder="Misalnya: Jam kirim" onChange={(e) => setTopic(e.target.value)} />}
        </Field>
        <Field label="Isi" hint="Tulis lengkap dan pasti, seperti menjelaskan ke admin baru." error={errors?.body}>
          {(p) => <Textarea {...p} rows={9} maxLength={3000} value={body} onChange={(e) => setBody(e.target.value)} />}
        </Field>
        <Field label="Dipakai di" error={errors?.scope}>
          {(p) => <Select {...p} className="w-64 max-sm:w-full" value={scope} options={optionsOf(SCOPE)} onChange={setScope} />}
        </Field>
        <div className="flex flex-wrap items-center gap-2">
          {note && (
            <Button tone="bad" className="mr-auto" onClick={() => setDrop(true)}>
              <Trash2 size={15} /> Hapus
            </Button>
          )}
          <Button className={note ? '' : 'ml-auto'} onClick={onClose}>
            Batal
          </Button>
          <Button type="submit" tone="main" busy={save.isPending}>
            Simpan
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
