import { QueryClient } from '@tanstack/react-query'
import { createApiClient } from '@canapp/api'
import { serverSays } from '../lib/clock'

/** The typed client of the server's API. */
export const api = createApiClient()

export const MINUTE = 60_000

/** The cache of what the server said, for React Query. */
export const queryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 5 * MINUTE, retry: 1, refetchOnWindowFocus: false } },
})

api.use({
  onResponse({ response }) {
    serverSays(response.headers.get('date'))
    // Signed out from another device, or by the administrator.
    if (response.status === 401) void queryClient.invalidateQueries({ queryKey: ['door'] })
    // The profile closed, for lack of use: its PIN is needed.
    if (response.status === 423) void queryClient.invalidateQueries({ queryKey: ['profiles'] })
  },
})
