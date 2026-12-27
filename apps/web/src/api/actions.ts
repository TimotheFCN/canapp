import { need, type Platform } from '@canapp/api'
import { api, queryClient } from './client'
import { queries } from './queries'

/** This device now belongs to another account, or to none. */
export async function doorChanged() {
  queryClient.removeQueries({ predicate: (q) => q.queryKey[0] !== 'door' })
  await queryClient.invalidateQueries({ queryKey: ['door'] })
}

let askPassword: () => Promise<boolean> = () => Promise.resolve(false)
export const onPasswordNeeded = (ask: () => Promise<boolean>) => {
  askPassword = ask
}

/** Makes a change that needs the password when it was not given lately.
    Nothing if the person prefers not to give it. */
export async function guarded<A extends { response: Response }>(change: () => Promise<A>): Promise<A | undefined> {
  const answer = await change()
  if (answer.response.status !== 403) return answer
  return (await askPassword()) ? change() : undefined
}

/** While the finger is still on a card, its page can already be on its way. */
export function expectTitle(profile: number, id: string) {
  void queryClient.prefetchQuery(queries.title(profile, id))
  if (id.startsWith('series:')) void queryClient.prefetchQuery(queries.episodes(profile, id))
}

/** What a profile watched or kept changed. */
export function personalChanged() {
  for (const key of ['home', 'title', 'channels']) void queryClient.invalidateQueries({ queryKey: [key] })
}

/** Puts the platforms in this order for this person. */
export async function orderPlatforms(profile: number, order: Platform[]) {
  const all = { queryKey: ['platforms', profile] }
  await queryClient.cancelQueries(all)
  queryClient.setQueryData(queries.platforms(profile).queryKey, order)
  await api.PUT('/api/platforms', { body: { profile, order: order.map((p) => p.id) } }).catch(() => undefined)
  void queryClient.invalidateQueries(all)
}

export async function setFavourite(profile: number, id: string, keep: boolean) {
  const params = { params: { query: { profile, id } } }
  await need(keep ? api.PUT('/api/favourite', params) : api.DELETE('/api/favourite', params))
  personalChanged()
}
