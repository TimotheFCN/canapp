import { QueryClient, queryOptions } from '@tanstack/react-query'
import createClient from 'openapi-fetch'
import type { components, paths } from './api-types'
import { serverSays } from './clock'

type Schemas = components['schemas']
export type Title = Schemas['Title']
export type Kind = Schemas['Kind']
export type Channel = Schemas['Channel']
export type Programme = Schemas['Programme']
export type Showing = Schemas['Showing']
export type Quality = Schemas['Quality']
export type Profile = Schemas['Profile']
export type NewProfile = Schemas['NewProfile']
export type NewSource = Schemas['NewSource']
export type Source = Schemas['Source']
export type Version = Schemas['Version']
export type Watch = Schemas['Watch']
export type Resume = Schemas['Resume']
export type Episode = Schemas['EpisodeCard']
export type Playing = Schemas['Playing']
export type Refusal = Schemas['Refusal']
export type Platform = Schemas['Platform']
export type Track = Schemas['Track']
export type PlayRequest = Schemas['Request']
export type Account = Schemas['Account']
export type AccountCard = Schemas['AccountCard']
export type Device = Schemas['Device']

export const api = createClient<paths>()

/** The body of an answer, or an error that React Query can show. */
export async function need<T>(answer: Promise<{ data?: T; response: Response }>): Promise<T> {
  const { data, response } = await answer
  if (!response.ok) throw new Error(`${response.status}`)
  return data as T
}

const MINUTE = 60_000

export const client = new QueryClient({
  defaultOptions: { queries: { staleTime: 5 * MINUTE, retry: 1, refetchOnWindowFocus: false } },
})

api.use({
  onResponse({ response }) {
    serverSays(response.headers.get('date'))
    // Signed out from another device, or by the administrator.
    if (response.status === 401) void client.invalidateQueries({ queryKey: ['door'] })
    // The profile closed, for lack of use: its PIN is needed.
    if (response.status === 423) void client.invalidateQueries({ queryKey: ['profiles'] })
  },
})

/** This device now belongs to another account, or to none. */
export async function doorChanged() {
  client.removeQueries({ predicate: (q) => q.queryKey[0] !== 'door' })
  await client.invalidateQueries({ queryKey: ['door'] })
}

let askPassword: () => Promise<boolean> = () => Promise.resolve(false)
export const onPasswordNeeded = (ask: () => Promise<boolean>) => { askPassword = ask }

/** Makes a change that needs the password when it was not given lately.
    Nothing if the person prefers not to give it. */
export async function guarded<A extends { response: Response }>(change: () => Promise<A>): Promise<A | undefined> {
  const answer = await change()
  if (answer.response.status !== 403) return answer
  return (await askPassword()) ? change() : undefined
}

/** The page of a title comes at once. What only its source knows follows. */
const untilComplete = { refetchInterval: (q: { state: { data?: { complete: boolean } } }) => (q.state.data?.complete === false ? 800 : false) } as const

export type Kinds = 'movie' | 'series'
export type Sort = Schemas['Sort']

export const queries = {
  door: () => queryOptions({ queryKey: ['door'], queryFn: () => need(api.GET('/api/door')) }),
  devices: () => queryOptions({ queryKey: ['devices'], queryFn: () => need(api.GET('/api/devices')) }),
  accounts: () => queryOptions({ queryKey: ['accounts'], queryFn: () => need(api.GET('/api/accounts')) }),
  profiles: () => queryOptions({ queryKey: ['profiles'], queryFn: () => need(api.GET('/api/profiles')) }),
  sources: () => queryOptions({
    queryKey: ['sources'],
    queryFn: () => need(api.GET('/api/sources')),
    // A source being read changes by itself.
    refetchInterval: (q) => (q.state.data?.some((s) => s.refreshing) ? 1500 : false),
  }),
  metadata: () => queryOptions({
    queryKey: ['metadata'],
    queryFn: () => need(api.GET('/api/metadata')),
    // Titles are completed in the background, for up to an hour.
    refetchInterval: (q) => (q.state.data?.left ? 5000 : false),
  }),
  markets: () => queryOptions({ queryKey: ['markets'], queryFn: () => need(api.GET('/api/markets')) }),
  home: (profile: number) => queryOptions({
    queryKey: ['home', profile],
    queryFn: () => need(api.GET('/api/home', { params: { query: { profile } } })),
    staleTime: MINUTE,
  }),
  genres: (profile: number, kind: Kind) => queryOptions({
    queryKey: ['genres', profile, kind],
    queryFn: () => need(api.GET('/api/genres', { params: { query: { profile, kind } } })),
  }),
  title: (profile: number, id: string) => queryOptions({
    queryKey: ['title', profile, id],
    queryFn: () => need(api.GET('/api/title', { params: { query: { profile, id } } })),
    ...untilComplete,
  }),
  similar: (profile: number, id: string) => queryOptions({
    queryKey: ['similar', profile, id],
    queryFn: () => need(api.GET('/api/similar', { params: { query: { profile, id } } })),
  }),
  platforms: (profile: number, kind?: Kinds) => queryOptions({
    queryKey: ['platforms', profile, kind],
    queryFn: () => need(api.GET('/api/platforms', { params: { query: { profile, kind } } })),
  }),
  episodes: (profile: number, id: string) => queryOptions({
    queryKey: ['episodes', profile, id],
    queryFn: () => need(api.GET('/api/episodes', { params: { query: { profile, id } } })),
    ...untilComplete,
  }),
  channels: (profile: number, market: string, event: boolean) => queryOptions({
    queryKey: ['channels', profile, market, event],
    queryFn: () => need(api.GET('/api/channels', { params: { query: { profile, market, event } } })),
    staleTime: MINUTE,
    refetchInterval: 2 * MINUTE,
  }),
  evening: (profile: number, market: string, from: number) => queryOptions({
    queryKey: ['evening', profile, market, from],
    queryFn: () => need(api.GET('/api/evening', { params: { query: { profile, market, from } } })),
  }),
  schedule: (profile: number, id: string) => queryOptions({
    queryKey: ['schedule', profile, id],
    queryFn: () => need(api.GET('/api/schedule', { params: { query: { profile, id } } })),
  }),
  search: (profile: number, q: string, kind: Kind, home: string) => queryOptions({
    queryKey: ['search', profile, q, kind, home],
    queryFn: () => need(api.GET('/api/search', { params: { query: { profile, q, kind, home, limit: 30 } } })),
  }),
  /** On one platform, or on all. */
  offered: (profile: number, kind: Kinds, platform: number | undefined, sort: Sort) => queryOptions({
    queryKey: ['offered', profile, kind, platform, sort],
    queryFn: () => need(api.GET('/api/search', { params: { query: { profile, kind, platform, sort, limit: 30 } } })),
  }),
  programmes: (profile: number, q: string) => queryOptions({
    queryKey: ['programmes', profile, q],
    queryFn: () => need(api.GET('/api/search/programmes', { params: { query: { profile, q } } })),
    staleTime: MINUTE,
  }),
}

/** While the finger is still on a card, its page can already be on its way. */
export function expectTitle(profile: number, id: string) {
  void client.prefetchQuery(queries.title(profile, id))
  if (id.startsWith('series:')) void client.prefetchQuery(queries.episodes(profile, id))
}

/** What a profile watched or kept changed. */
export function personalChanged() {
  for (const key of ['home', 'title', 'channels']) void client.invalidateQueries({ queryKey: [key] })
}

/** Puts the platforms in this order for this person. */
export async function orderPlatforms(profile: number, order: Platform[]) {
  const all = { queryKey: ['platforms', profile] }
  await client.cancelQueries(all)
  client.setQueryData(queries.platforms(profile).queryKey, order)
  await api.PUT('/api/platforms', { body: { profile, order: order.map((p) => p.id) } }).catch(() => undefined)
  void client.invalidateQueries(all)
}

export async function setFavourite(profile: number, id: string, keep: boolean) {
  const params = { params: { query: { profile, id } } }
  await need(keep ? api.PUT('/api/favourite', params) : api.DELETE('/api/favourite', params))
  personalChanged()
}
