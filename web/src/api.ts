import { QueryClient, queryOptions } from '@tanstack/react-query'
import createClient from 'openapi-fetch'
import type { components, paths } from './api-types'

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

// Signed out from another device, or by the administrator.
api.use({
  onResponse({ response }) {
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
  }),
  episodes: (profile: number, id: string) => queryOptions({
    queryKey: ['episodes', profile, id],
    queryFn: () => need(api.GET('/api/episodes', { params: { query: { profile, id } } })),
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
  programmes: (profile: number, q: string) => queryOptions({
    queryKey: ['programmes', profile, q],
    queryFn: () => need(api.GET('/api/search/programmes', { params: { query: { profile, q } } })),
    staleTime: MINUTE,
  }),
}

/** What a profile watched or kept changed. */
export function personalChanged() {
  for (const key of ['home', 'title', 'channels']) void client.invalidateQueries({ queryKey: [key] })
}

export async function setFavourite(profile: number, id: string, keep: boolean) {
  const params = { params: { query: { profile, id } } }
  await need(keep ? api.PUT('/api/favourite', params) : api.DELETE('/api/favourite', params))
  personalChanged()
}
