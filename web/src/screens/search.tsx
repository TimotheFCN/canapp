import { useQueries } from '@tanstack/react-query'
import { Search as Glass, SearchX, X } from 'lucide-react'
import { useDeferredValue, useEffect, useRef, useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import { queries } from '../api'
import { useMe, useSpeech } from '../me'
import { Card, Failed, Logo, Message, playPath, PosterRowSkeleton, Row } from '../parts'

const RECENT = 'canapp.searches'

function recent(): string[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(RECENT) ?? '[]')
    return Array.isArray(kept) ? kept.filter((s) => typeof s === 'string') : []
  } catch {
    return []
  }
}

export function Search() {
  const t = useSpeech()
  const { profile } = useMe()
  const [query, setQuery] = useSearchParams()
  const [text, setText] = useState(query.get('q') ?? '')
  const q = useDeferredValue(text.trim())
  const input = useRef<HTMLInputElement>(null)

  // Kept in the address, to find the same results when coming back.
  useEffect(() => {
    const wait = setTimeout(() => setQuery(q ? { q } : {}, { replace: true, preventScrollReset: true }), 300)
    return () => clearTimeout(wait)
  }, [q, setQuery])
  useEffect(() => { if (!text) input.current?.focus() }, []) // eslint-disable-line

  const kinds = ['live', 'movie', 'series'] as const
  const [live, films, series] = useQueries({
    queries: kinds.map((kind) => ({ ...queries.search(q, kind, profile.market), enabled: q.length > 1, placeholderData: <T,>(old: T) => old })),
  })
  const all = [live!, films!, series!]
  const remember = () => localStorage.setItem(RECENT, JSON.stringify([q, ...recent().filter((s) => s !== q)].slice(0, 6)))
  const waiting = q.length > 1 && all.some((r) => r.isPending)
  const found = all.some((r) => (r.data?.length ?? 0) > 0)

  return (
    <div className="page search">
      <h1 className="hidden">{t.search}</h1>
      <div className="search-box">
        <Glass aria-hidden="true" />
        <input ref={input} className="input" type="search" enterKeyHint="search" autoComplete="off" spellCheck={false} aria-label={t.searchHint} placeholder={t.searchHint} value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') e.currentTarget.blur() }} />
        {text && <button className="button plain round" onClick={() => { setText(''); input.current?.focus() }} aria-label={t.clear}><X /></button>}
      </div>
      {q.length < 2 ? (
        <Message icon={<Glass />} title={t.searchEmpty}>
          <p className="quiet">{t.searchEmptyHint}</p>
          {recent().length > 0 && (
            <div className="recent">
              <p className="quiet">{t.recentSearches}</p>
              {recent().map((s) => <button key={s} className="button" onClick={() => setText(s)}>{s}</button>)}
            </div>
          )}
        </Message>
      ) : all.some((r) => r.isError) ? (
        <Failed retry={() => all.forEach((r) => void r.refetch())} />
      ) : waiting && !found ? (
        <PosterRowSkeleton />
      ) : !found ? (
        <Message icon={<SearchX />} title={t.nothing(q)}><p className="quiet">{t.nothingHint}</p></Message>
      ) : (
        <div onClickCapture={remember} className="results">
          {live!.data!.length > 0 && (
            <Row title={t.channels} className="logos">
              {live!.data!.map((c) => (
                <li key={c.id}>
                  <Link to={playPath(c.id)} className="card">
                    <Logo id={c.id} name={c.name} profile={profile.id} image={c.image} />
                    <span className="card-name">{c.name}</span>
                    {c.market && c.market !== profile.market && <span className="card-more">{t.market(c.market)}</span>}
                  </Link>
                </li>
              ))}
            </Row>
          )}
          {films!.data!.length > 0 && <Row title={t.films}>{films!.data!.map((x) => <li key={x.id}><Card title={x} /></li>)}</Row>}
          {series!.data!.length > 0 && <Row title={t.series}>{series!.data!.map((x) => <li key={x.id}><Card title={x} /></li>)}</Row>}
        </div>
      )}
    </div>
  )
}
