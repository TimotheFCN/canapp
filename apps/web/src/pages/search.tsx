import { useQueries, useQuery } from '@tanstack/react-query'
import { Search as Glass, SearchX, X } from 'lucide-react'
import { useDeferredValue, useEffect, useRef, useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import { queries, type Showing } from '../api'
import { useSession } from '../app/session'
import { Card } from '../components/card'
import { Failed, Message } from '../components/message'
import { ChannelLogo } from '../components/picture'
import { PosterRowSkeleton, Row } from '../components/row'
import { dayOf, OnAir, ProgrammeSheet, stateOf } from '../features/guide/programme'
import { useI18n } from '../i18n'
import { present } from '../lib/clock'
import { playPath } from '../lib/paths'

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
  const t = useI18n()
  const { profile } = useSession()
  const [query, setQuery] = useSearchParams()
  const [text, setText] = useState(query.get('q') ?? '')
  const q = useDeferredValue(text.trim())
  const input = useRef<HTMLInputElement>(null)

  // Kept in the address, to find the same results when coming back.
  useEffect(() => {
    const wait = setTimeout(() => setQuery(q ? { q } : {}, { replace: true, preventScrollReset: true }), 300)
    return () => clearTimeout(wait)
  }, [q, setQuery])
  useEffect(() => {
    if (!text) input.current?.focus()
  }, []) // oxlint-disable-line react-hooks/exhaustive-deps -- only as the page opens

  const asked = { enabled: q.length > 1, placeholderData: <T,>(old: T) => old }
  const kinds = ['live', 'movie', 'series'] as const
  const titles = useQueries({
    queries: kinds.map((kind) => ({ ...queries.search(profile.id, q, kind, profile.market), ...asked })),
  })
  const onTv = useQuery({ ...queries.programmes(profile.id, q), ...asked })
  const [open, setOpen] = useState<Showing>()
  const all = [...titles, onTv]
  // Each answers in its own time.
  const [live = [], films = [], series = []] = titles.map((r) => r.data ?? [])
  const programmes = onTv.data ?? []
  const remember = () =>
    localStorage.setItem(RECENT, JSON.stringify([q, ...recent().filter((s) => s !== q)].slice(0, 6)))
  const waiting = q.length > 1 && all.some((r) => r.isPending)
  const found = all.some((r) => (r.data?.length ?? 0) > 0)

  return (
    <div className="page search">
      <h1 className="hidden">{t.search}</h1>
      <div className="search-box">
        <Glass aria-hidden="true" />
        <input
          ref={input}
          type="search"
          enterKeyHint="search"
          autoComplete="off"
          spellCheck={false}
          aria-label={t.searchHint}
          placeholder={t.searchHint}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') e.currentTarget.blur()
          }}
        />
        {text && (
          <button
            className="button plain round"
            onClick={() => {
              setText('')
              input.current?.focus()
            }}
            aria-label={t.clear}
          >
            <X />
          </button>
        )}
      </div>
      {q.length < 2 ? (
        <Before choose={setText} />
      ) : all.some((r) => r.isError) ? (
        <Failed retry={() => all.forEach((r) => void r.refetch())} />
      ) : waiting && !found ? (
        <PosterRowSkeleton />
      ) : !found ? (
        <Message icon={<SearchX />} title={t.nothing(q)} />
      ) : (
        <div onClickCapture={remember} className="results">
          {live.length > 0 && (
            <Row title={t.channels} className="logos">
              {live.map((c) => (
                <li key={c.id}>
                  <Link to={playPath(c.id)} className="card">
                    <ChannelLogo id={c.id} name={c.name} profile={profile.id} image={c.image} />
                    <span className="card-name">{c.name}</span>
                    {c.market && c.market !== profile.market && <span className="card-more">{t.market(c.market)}</span>}
                  </Link>
                </li>
              ))}
            </Row>
          )}
          {films.length > 0 && (
            <Row title={t.films}>
              {films.map((x) => (
                <li key={x.id}>
                  <Card title={x} />
                </li>
              ))}
            </Row>
          )}
          {series.length > 0 && (
            <Row title={t.series}>
              {series.map((x) => (
                <li key={x.id}>
                  <Card title={x} />
                </li>
              ))}
            </Row>
          )}
          {programmes.length > 0 && (
            <Row title={t.onTv} className="logos">
              {programmes.map((s) => (
                <li key={`${s.channel.id} ${s.programme.start}`}>
                  <OnTv showing={s} open={() => setOpen(s)} />
                </li>
              ))}
            </Row>
          )}
          {open && (
            <ProgrammeSheet
              channel={open.channel}
              replayDays={open.replay_days}
              programme={open.programme}
              close={() => setOpen(undefined)}
            />
          )}
        </div>
      )}
    </div>
  )
}

/** While nothing is typed: what was looked for, and what everyone watches. */
function Before({ choose }: { choose: (text: string) => void }) {
  const t = useI18n()
  const { profile } = useSession()
  const films = useQuery(queries.offered(profile.id, 'movie', undefined, 'popular'))
  const series = useQuery(queries.offered(profile.id, 'series', undefined, 'popular'))
  const [searches] = useState(recent)
  return (
    <>
      {searches.length > 0 && (
        <section className="recent">
          <h2>{t.recentSearches}</h2>
          <div>
            {searches.map((s) => (
              <button key={s} className="button" onClick={() => choose(s)}>
                <Glass aria-hidden="true" />
                {s}
              </button>
            ))}
          </div>
        </section>
      )}
      <div className="results">
        {[[t.popularFilms, films] as const, [t.popularSeries, series] as const].map(([name, titles]) =>
          titles.isPending ? (
            <PosterRowSkeleton key={name} />
          ) : (
            !!titles.data?.length && (
              <Row key={name} title={name}>
                {titles.data.map((x) => (
                  <li key={x.id}>
                    <Card title={x} />
                  </li>
                ))}
              </Row>
            )
          ),
        )}
      </div>
    </>
  )
}

function OnTv({ showing: { channel, replay_days, programme: p }, open }: { showing: Showing; open: () => void }) {
  const t = useI18n()
  const { profile } = useSession()
  const on = stateOf(p, replay_days, present()).when === 'on'
  return (
    <button className="card" onClick={open}>
      <span className="still">
        <ChannelLogo id={channel.id} name={channel.name} profile={profile.id} image={channel.image} />
        {on && <OnAir now={p} />}
      </span>
      <span className="card-name">{p.title}</span>
      <span className="card-more">{on ? t.now : `${t.day(dayOf(p.start))}, ${t.time(p.start)}`}</span>
    </button>
  )
}
