import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { SearchX } from 'lucide-react'
import { useEffect, useRef } from 'react'
import { useSearchParams } from 'react-router'
import { api, need, queries, type Sort } from '../api'
import { useSession } from '../app/session'
import { useAmbientLight } from '../components/ambient-background'
import { Card } from '../components/card'
import { Choices } from '../components/choices'
import { Failed, Message } from '../components/message'
import { PlatformLogo } from '../components/picture'
import { Pick } from '../components/sheet'
import { useI18n } from '../i18n'

const PAGE = 60
const SORTS: Sort[] = ['popular', 'recent', 'name']

export function Browse({ kind }: { kind: 'movie' | 'series' }) {
  const t = useI18n()
  const { profile } = useSession()
  const [query, setQuery] = useSearchParams()
  const change = (key: string, value?: string) =>
    setQuery(
      (q) => {
        if (value) q.set(key, value)
        else q.delete(key)
        return q
      },
      { replace: true },
    )
  const genre = query.get('genre') ?? 'all'
  const sort = SORTS.find((s) => s === query.get('sort')) ?? 'popular'
  const platform = Number(query.get('platform')) || undefined
  const genres = useQuery(queries.genres(profile.id, kind))
  const platforms = useQuery(queries.platforms(profile.id, kind))
  useAmbientLight(platforms.data?.find((p) => p.id === platform)?.logo)
  const titles = useInfiniteQuery({
    queryKey: ['browse', profile.id, kind, genre, sort, platform],
    queryFn: ({ pageParam }) =>
      need(
        api.GET('/api/search', {
          params: {
            query: {
              profile: profile.id,
              kind,
              sort,
              platform,
              genre: genre === 'all' ? undefined : genre,
              limit: PAGE,
              offset: pageParam,
            },
          },
        }),
      ),
    initialPageParam: 0,
    getNextPageParam: (last, all) => (last.length < PAGE ? undefined : all.length * PAGE),
  })

  const { hasNextPage, isFetchingNextPage, fetchNextPage } = titles
  const end = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!hasNextPage || isFetchingNextPage) return
    // Well before the end is seen, so that it never is.
    const seen = new IntersectionObserver(
      (e) => {
        if (e.some((x) => x.isIntersecting)) void fetchNextPage()
      },
      { rootMargin: '1200px' },
    )
    seen.observe(end.current!)
    return () => seen.disconnect()
  }, [hasNextPage, isFetchingNextPage, fetchNextPage])

  const choices = [{ id: 'all', text: t.all }, ...(genres.data ?? []).map((g) => ({ id: g.id, text: t.genre(g.id) }))]
  return (
    <div className="page">
      <div className="page-top">
        <h1>{kind === 'movie' ? t.films : t.series}</h1>
        <Pick
          label={t.sortBy}
          of={[
            { id: 'popular', text: t.popular },
            { id: 'recent', text: t.recent },
            { id: 'name', text: t.alphabetical },
          ]}
          value={sort}
          choose={(id) => change('sort', id)}
        />
      </div>
      {!!platforms.data?.length && (
        <div className="platform-choices" role="group" aria-label={t.platforms}>
          {platforms.data.map((p) => (
            <button
              key={p.id}
              aria-pressed={p.id === platform}
              aria-label={p.name}
              title={p.name}
              onClick={() => change('platform', p.id === platform ? undefined : String(p.id))}
            >
              <PlatformLogo platform={p} />
            </button>
          ))}
        </div>
      )}
      <Choices
        key={genres.isSuccess ? 'all' : 'none'}
        of={choices}
        value={genre}
        choose={(id) => change('genre', id)}
        label={kind === 'movie' ? t.films : t.series}
      />
      {titles.isError ? (
        <Failed retry={() => void titles.refetch()} />
      ) : titles.data?.pages[0]?.length === 0 ? (
        <Message icon={<SearchX />} title={t.nothingHere} />
      ) : (
        <ul className="grid">
          {titles.data?.pages.flat().map((x) => (
            <li key={x.id}>
              <Card title={x} />
            </li>
          ))}
          {(titles.isPending || isFetchingNextPage) &&
            Array.from({ length: 18 }, (_, i) => (
              <li key={i} aria-hidden="true">
                <div className="skeleton poster" />
              </li>
            ))}
        </ul>
      )}
      <div ref={end} />
    </div>
  )
}
