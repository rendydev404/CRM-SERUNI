/** Kesalahan dari server. `message` sudah berbahasa Indonesia dan boleh langsung ditampilkan. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
    readonly fields: Record<string, string> = {},
  ) {
    super(message)
  }
}

let onExpired = () => {}
/** Dipanggil saat sesi berakhir (401) di permintaan mana pun. */
export const whenExpired = (fn: () => void) => {
  onExpired = fn
}

export type Query = Record<string, string | number | boolean | null | undefined>
export const qs = (q?: Query) => {
  const p = new URLSearchParams()
  for (const [k, v] of Object.entries(q ?? {})) if (v !== undefined && v !== null && v !== '') p.set(k, String(v))
  const s = p.toString()
  return s ? `?${s}` : ''
}

async function send<T>(method: string, path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  const form = body instanceof FormData
  let res: Response
  try {
    res = await fetch(`/api${path}`, {
      method,
      signal,
      headers: { ...(method === 'GET' ? {} : { 'x-crm': '1' }), ...(body !== undefined && !form ? { 'content-type': 'application/json' } : {}) },
      body: body === undefined ? undefined : form ? body : JSON.stringify(body),
    })
  } catch (e) {
    if (e instanceof DOMException && e.name === 'AbortError') throw e
    throw new ApiError(0, 'Tidak bisa terhubung ke server. Periksa internet, lalu coba lagi.')
  }
  const text = await res.text()
  let json: unknown
  try {
    json = text ? JSON.parse(text) : undefined
  } catch {
    json = undefined
  }
  if (res.ok) return json as T
  const e = (json ?? {}) as { message?: string; fields?: Record<string, string> }
  if (res.status === 401) onExpired()
  throw new ApiError(res.status, e.message ?? 'Ada gangguan di server. Coba lagi sebentar.', e.fields)
}

export const api = {
  get: <T>(path: string, q?: Query, signal?: AbortSignal) => send<T>('GET', path + qs(q), undefined, signal),
  post: <T = void>(path: string, body?: unknown) => send<T>('POST', path, body),
  put: <T = void>(path: string, body?: unknown) => send<T>('PUT', path, body),
  delete: <T = void>(path: string) => send<T>('DELETE', path),
}
