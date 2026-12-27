import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'
import { useSearchParams } from 'react-router'
import { api, need, queries } from '../api'
import { useMe, useSpeech } from '../me'
import { Card, Choices, Failed } from '../parts'

const PAGE = 60

export function Browse({ kind }: { kind: 'movie' | 'series' }) {
  const t = useSpeech()
  const { profile } = useMe()
  const [query, setQuery] = useSearchParams()
  const change = (key: string, value: string) => setQuery((q) => { q.set(key, value); return q }, { replace: true })
  const genre = query.get('genre') ?? 'all'
  const sort = query.get('sort') === 'name' ? 'name' : 'recent'
  const genres = useQuery(queries.genres(profile.id, kind))
  const titles = useInfiniteQuery({
    queryKey: ['browse', profile.id, kind, genre, sort],
    queryFn: ({ pageParam }) => need(api.GET('/api/search', { params: { query: { profile: profile.id, kind, sort, genre: genre === 'all' ? undefined : genre, limit: PAGE, offset: pageParam } } })),
    initialPageParam: 0,
    getNextPageParam: (last, all) => (last.length < PAGE ? undefined : all.length * PAGE),
  })

  const { hasNextPage, isFetchingNextPage, fetchNextPage } = titles
  const end = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!hasNextPage || isFetchingNextPage) return
    // Well before the end is seen, so that it never is.
    const seen = new IntersectionObserver((e) => { if (e.some((x) => x.isIntersecting)) void fetchNextPage() }, { rootMargin: '1200px' })
    seen.observe(end.current!)
    return () => seen.disconnect()
  }, [hasNextPage, isFetchingNextPage, fetchNextPage])

  const choices = [{ id: 'all', text: t.all }, ...(genres.data ?? []).map((g) => ({ id: g.id, text: t.Genre(g.id) }))]
  return (
    <div className="page">
      <div className="page-top">
        <h1>{kind === 'movie' ? t.films : t.series}</h1>
        <label className="inline-field">
          <span>{t.sortBy}</span>
          <select className="input" value={sort} onChange={(e) => change('sort', e.target.value)}>
            <option value="recent">{t.recent}</option>
            <option value="name">{t.alphabetical}</option>
          </select>
        </label>
      </div>
      <Choices key={genres.isSuccess ? 'all' : 'none'} of={choices} value={genre} choose={(id) => change('genre', id)} label={kind === 'movie' ? t.films : t.series} />
      {titles.isError ? (
        <Failed retry={() => void titles.refetch()} />
      ) : (
        <ul className="grid">
          {titles.data?.pages.flat().map((x) => <li key={x.id}><Card title={x} /></li>)}
          {(titles.isPending || isFetchingNextPage) && Array.from({ length: 18 }, (_, i) => <li key={i} aria-hidden="true"><div className="skeleton poster" /></li>)}
        </ul>
      )}
      <div ref={end} />
    </div>
  )
}
