import './styles.css'
import { MutationCache, QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider } from '@tanstack/react-router'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { Toaster } from 'sonner'
import { ApiError, whenExpired } from './api/client'
import { makeRouter } from './router'

const client = new QueryClient({
  defaultOptions: { queries: { staleTime: 20_000, gcTime: 10 * 60_000, retry: (n, e) => n < 2 && !(e instanceof ApiError && e.status >= 400 && e.status < 500) } },
  // Perubahan apa pun (impor, customer, …) menandai data lain basi; yang sedang tampil langsung diambil ulang. Tidak ditunggu,
  // supaya pesan berhasil dan pindah halaman tidak tertahan. Isi unggahan tidak berubah oleh mutasi lain.
  mutationCache: new MutationCache({
    onSuccess: (_data, _vars, _ctx, mutation) => {
      if (!mutation.meta?.quiet) void client.invalidateQueries({ predicate: (q) => q.queryKey[0] !== 'me' && q.queryKey[0] !== 'upload' })
    },
  }),
})
whenExpired(() => client.setQueryData(['me'], null))

const router = makeRouter()
declare module '@tanstack/react-router' {
  interface Register {
    router: typeof router
  }
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
      <Toaster position="bottom-center" offset={24} mobileOffset={{ bottom: 88 }} toastOptions={{ className: 'toast' }} />
    </QueryClientProvider>
  </StrictMode>,
)
