import { queryOptions, useSuspenseQuery } from '@tanstack/react-query'
import { api } from './client'
import type { Me } from './types/Me'

export const meQuery = queryOptions({ queryKey: ['me'], queryFn: () => api.get<Me | null>('/auth/me'), staleTime: 5 * 60_000 })
/** Pengguna yang sedang masuk. Hanya dipakai di dalam Shell (sudah pasti masuk). */
export const useMe = () => useSuspenseQuery(meQuery).data!
