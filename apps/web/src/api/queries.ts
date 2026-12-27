import { queryOptions } from '@tanstack/react-query'
import { need, type Kind, type Sort } from '@canapp/api'
import { api, MINUTE } from './client'

/** The page of a title comes at once. What only its source knows follows. */
const untilComplete = {
  refetchInterval: (q: { state: { data?: { complete: boolean } } }) => (q.state.data?.complete === false ? 800 : false),
} as const

export type Kinds = 'movie' | 'series'

export const queries = {
  door: () => queryOptions({ queryKey: ['door'], queryFn: () => need(api.GET('/api/door')) }),
  devices: () => queryOptions({ queryKey: ['devices'], queryFn: () => need(api.GET('/api/devices')) }),
  accounts: () => queryOptions({ queryKey: ['accounts'], queryFn: () => need(api.GET('/api/accounts')) }),
  profiles: () => queryOptions({ queryKey: ['profiles'], queryFn: () => need(api.GET('/api/profiles')) }),
  sources: () =>
    queryOptions({
      queryKey: ['sources'],
      queryFn: () => need(api.GET('/api/sources')),
      // A source being read changes by itself.
      refetchInterval: (q) => (q.state.data?.some((s) => s.refreshing) ? 1500 : false),
    }),
  metadata: () =>
    queryOptions({
      queryKey: ['metadata'],
      queryFn: () => need(api.GET('/api/metadata')),
      // Titles are completed in the background, for up to an hour.
      refetchInterval: (q) => (q.state.data?.left ? 5000 : false),
    }),
  markets: () => queryOptions({ queryKey: ['markets'], queryFn: () => need(api.GET('/api/markets')) }),
  home: (profile: number) =>
    queryOptions({
      queryKey: ['home', profile],
      queryFn: () => need(api.GET('/api/home', { params: { query: { profile } } })),
      staleTime: MINUTE,
    }),
  genres: (profile: number, kind: Kind) =>
    queryOptions({
      queryKey: ['genres', profile, kind],
      queryFn: () => need(api.GET('/api/genres', { params: { query: { profile, kind } } })),
    }),
  title: (profile: number, id: string) =>
    queryOptions({
      queryKey: ['title', profile, id],
      queryFn: () => need(api.GET('/api/title', { params: { query: { profile, id } } })),
      ...untilComplete,
    }),
  similar: (profile: number, id: string) =>
    queryOptions({
      queryKey: ['similar', profile, id],
      queryFn: () => need(api.GET('/api/similar', { params: { query: { profile, id } } })),
    }),
  platforms: (profile: number, kind?: Kinds) =>
    queryOptions({
      queryKey: ['platforms', profile, kind],
      queryFn: () => need(api.GET('/api/platforms', { params: { query: { profile, kind } } })),
    }),
  episodes: (profile: number, id: string) =>
    queryOptions({
      queryKey: ['episodes', profile, id],
      queryFn: () => need(api.GET('/api/episodes', { params: { query: { profile, id } } })),
      ...untilComplete,
    }),
  channels: (profile: number, market: string, event: boolean) =>
    queryOptions({
      queryKey: ['channels', profile, market, event],
      queryFn: () => need(api.GET('/api/channels', { params: { query: { profile, market, event } } })),
      staleTime: MINUTE,
      refetchInterval: 2 * MINUTE,
    }),
  evening: (profile: number, market: string, from: number) =>
    queryOptions({
      queryKey: ['evening', profile, market, from],
      queryFn: () => need(api.GET('/api/evening', { params: { query: { profile, market, from } } })),
    }),
  schedule: (profile: number, id: string) =>
    queryOptions({
      queryKey: ['schedule', profile, id],
      queryFn: () => need(api.GET('/api/schedule', { params: { query: { profile, id } } })),
    }),
  search: (profile: number, q: string, kind: Kind, home: string) =>
    queryOptions({
      queryKey: ['search', profile, q, kind, home],
      queryFn: () => need(api.GET('/api/search', { params: { query: { profile, q, kind, home, limit: 30 } } })),
    }),
  /** On one platform, or on all. */
  offered: (profile: number, kind: Kinds, platform: number | undefined, sort: Sort) =>
    queryOptions({
      queryKey: ['offered', profile, kind, platform, sort],
      queryFn: () => need(api.GET('/api/search', { params: { query: { profile, kind, platform, sort, limit: 30 } } })),
    }),
  programmes: (profile: number, q: string) =>
    queryOptions({
      queryKey: ['programmes', profile, q],
      queryFn: () => need(api.GET('/api/search/programmes', { params: { query: { profile, q } } })),
      staleTime: MINUTE,
    }),
}
