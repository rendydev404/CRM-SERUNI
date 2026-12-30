import { useMutation, useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { toast } from 'sonner'
import { ApiError, api } from '@/api/client'
import type { UserInput } from '@/api/types/UserInput'
import type { UserRow } from '@/api/types/UserRow'
import { PageTitle } from '@/app/Shell'
import { Button, Card, Chip, Dialog, ErrorBox, Field, Input, Select, Skeleton } from '@/ui'

export default function Users() {
  const [edit, setEdit] = useState<UserRow | 'new'>()
  const q = useQuery({ queryKey: ['users'], queryFn: ({ signal }) => api.get<UserRow[]>('/users', undefined, signal) })
  return (
    <>
      <PageTitle title="Pengguna" note="Admin mengatur template dan akun. CS mengimpor data dan melihat customer.">
        <Button data-tour="users" onClick={() => setEdit('new')}>Tambah pengguna</Button>
      </PageTitle>
      {q.isError ? (
        <ErrorBox error={q.error} retry={() => q.refetch()} />
      ) : (
        <Card>
          {!q.data ? (
            <Skeleton rows={3} />
          ) : (
            <ul className="divide-y">
              {q.data.map((u) => (
                <li key={u.id} className="flex flex-wrap items-center gap-3 px-4 py-3 sm:px-5">
                  <div className="min-w-0 flex-1">
                    <span className="block truncate font-semibold">{u.name}</span>
                    <span className="block truncate text-[13px] text-muted">{u.email}</span>
                  </div>
                  <Chip tone={!u.active ? 'bad' : u.role === 'admin' ? 'info' : 'plain'}>{!u.active ? 'Nonaktif' : u.role === 'admin' ? 'Admin' : 'CS'}</Chip>
                  <Button small onClick={() => setEdit(u)}>
                    Ubah
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </Card>
      )}
      {edit && <Form user={edit === 'new' ? undefined : edit} onClose={() => setEdit(undefined)} />}
    </>
  )
}

function Form({ user, onClose }: { user?: UserRow; onClose: () => void }) {
  const [f, setF] = useState<UserInput>({ name: user?.name ?? '', email: user?.email ?? '', role: user?.role ?? 'cs', active: user?.active ?? true, password: '' })
  const save = useMutation({ mutationFn: () => (user ? api.put(`/users/${user.id}`, f) : api.post('/users', f)), onSuccess: () => (toast.success('Pengguna disimpan.'), onClose()) })
  const err = save.error instanceof ApiError ? save.error.fields : {}
  return (
    <Dialog title={user ? `Ubah ${user.name}` : 'Tambah pengguna'} onClose={onClose}>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault()
          save.mutate()
        }}
      >
        <Field label="Nama" error={err.name}>{(x) => <Input value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} {...x} />}</Field>
        <Field label="Email" error={err.email}>{(x) => <Input type="email" autoComplete="off" value={f.email} onChange={(e) => setF({ ...f, email: e.target.value })} {...x} />}</Field>
        <Field label="Kata sandi" error={err.password} hint={user ? 'Kosongkan bila tidak diganti.' : 'Minimal 8 karakter.'}>
          {(x) => <Input type="password" autoComplete="new-password" value={f.password} onChange={(e) => setF({ ...f, password: e.target.value })} {...x} />}
        </Field>
        <Field label="Peran" error={err.role}>
          {(x) => (
            <Select value={f.role} onChange={(e) => setF({ ...f, role: e.target.value })} {...x}>
              <option value="cs">CS</option>
              <option value="admin">Admin</option>
            </Select>
          )}
        </Field>
        <label className="flex items-center gap-2.5 font-semibold">
          <input type="checkbox" className="size-4 accent-(--brand)" checked={f.active} onChange={(e) => setF({ ...f, active: e.target.checked })} /> Boleh masuk
        </label>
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
