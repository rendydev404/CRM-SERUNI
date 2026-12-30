import { useMutation } from '@tanstack/react-query'
import { useState } from 'react'
import { toast } from 'sonner'
import { ApiError, api } from '@/api/client'
import { useMe } from '@/api/me'
import { PageTitle } from '@/app/Shell'
import { Button, Card, Field, Input } from '@/ui'

export default function Profile() {
  const me = useMe()
  const [current, setCurrent] = useState('')
  const [next, setNext] = useState('')
  const save = useMutation({
    mutationFn: () => api.post('/auth/password', { current, new: next }),
    onSuccess: () => {
      toast.success('Kata sandi diganti. Perangkat lain harus masuk lagi.')
      setCurrent('')
      setNext('')
    },
    onError: (e) => !(e instanceof ApiError && Object.keys(e.fields).length) && toast.error(e.message),
  })
  const err = save.error instanceof ApiError ? save.error.fields : {}
  return (
    <>
      <PageTitle title={me.name} note={`${me.email}, ${me.role === 'admin' ? 'Admin' : 'CS'}`} />
      <Card title="Ganti kata sandi" className="max-w-md">
        <form
          className="grid gap-4 border-t p-4 sm:p-5"
          onSubmit={(e) => {
            e.preventDefault()
            save.mutate()
          }}
        >
          <Field label="Kata sandi sekarang" error={err.current}>{(x) => <Input type="password" required autoComplete="current-password" value={current} onChange={(e) => setCurrent(e.target.value)} {...x} />}</Field>
          <Field label="Kata sandi baru" error={err.new} hint="Minimal 8 karakter.">{(x) => <Input type="password" required autoComplete="new-password" value={next} onChange={(e) => setNext(e.target.value)} {...x} />}</Field>
          <Button type="submit" busy={save.isPending} className="justify-self-start">
            Ganti kata sandi
          </Button>
        </form>
      </Card>
    </>
  )
}
