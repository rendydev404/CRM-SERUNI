import { useQuery } from '@tanstack/react-query'
import { type ComponentType, useEffect, useState } from 'react'
import { meQuery } from '@/api/me'
import { ErrorBox } from '@/ui'
import { Shell } from './Shell'

/** Memuat layar masuk tanpa Suspense, yang menahan isinya 300 ms setelah penggantinya tampil. */
function LoginPage() {
  const [page, setPage] = useState<{ Login: ComponentType } | { error: unknown }>()
  useEffect(() => {
    import('@/pages/Login').then((m) => setPage({ Login: m.default }), (error: unknown) => setPage({ error }))
  }, [])
  if (!page) return null
  if ('error' in page) throw page.error
  return <page.Login />
}

/** Belum masuk: layar masuk di alamat yang sama, jadi setelah masuk langsung kembali ke halaman yang dituju. */
export function Gate() {
  const me = useQuery(meQuery)
  if (me.isPending) return null
  if (me.isError) {
    return (
      <div className="mx-auto max-w-lg p-6 pt-24">
        <ErrorBox error={me.error} retry={() => me.refetch()} />
      </div>
    )
  }
  return me.data ? (
    <Shell />
  ) : (
    <LoginPage />
  )
}
