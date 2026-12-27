import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, Check, Layers, Play, Plus, RotateCcw } from 'lucide-react'
import { useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { queries, setFavourite, type Episode, type Title, type Version, type Watch } from '../api'
import { useMe, useSpeech } from '../me'
import { Card, Choices, Failed, NotFound, Picture, playPath, QUALITY, Row, Sheet, sized } from '../parts'
import type { Speech } from '../i18n'
import { Facts } from './home'

const finished = (w: Watch) => w.duration > 0 && w.position >= w.duration * 0.93

/** The card that was pressed already knows the name and poster. */
function useKnownTitle(id: string): Title | undefined {
  const cache = useQueryClient()
  const [known] = useState(() => {
    const look = (x: unknown): Title | undefined => {
      if (!x || typeof x !== 'object') return
      if ('id' in x && x.id === id && 'versions' in x && typeof x.versions === 'number') return x as Title
      for (const value of Object.values(x)) {
        const found = look(value)
        if (found) return found
      }
    }
    return cache.getQueryCache().getAll().map((q) => look(q.state.data)).find(Boolean)
  })
  return known
}

export function TitlePage() {
  const { id = '' } = useParams()
  // A new page for each title, not the old one with new content.
  return <OneTitle key={id} id={id} />
}

function OneTitle({ id }: { id: string }) {
  const t = useSpeech()
  const go = useNavigate()
  const { profile } = useMe()
  const page = useQuery(queries.title(profile.id, id))
  const known = useKnownTitle(id)
  const [choosing, setChoosing] = useState(false)
  if (page.isError) return page.error.message === '404' ? <NotFound /> : <div className="page"><Failed retry={() => void page.refetch()} /></div>
  const title = page.data?.title ?? known
  if (!title) return <div className="page" />
  const { details, versions = [], similar = [], favourite = false, watched = [] } = page.data ?? {}
  const film = title.kind === 'movie'
  const started = film ? watched.find((w) => w.position > 30 && !finished(w)) : undefined

  return (
    <article className="title">
      <div className="title-back" aria-hidden="true">
        {details && (details.backdrop
          ? <img key="wide" src={sized(details.backdrop, 'w1280')} alt="" />
          : title.image && <img key="blurred" className="blurred" src={sized(title.image, 'w342')} alt="" />)}
      </div>
      <div className="title-in">
        <button className="button clear title-leave" onClick={() => (history.state?.idx > 0 ? go(-1) : go('/', { viewTransition: true }))}><ArrowLeft />{t.back}</button>
        <Picture src={sized(title.image, 'w342')} className="poster" style={{ viewTransitionName: 'poster' }} eager />
        <div className="title-text">
          <h1>{title.name}</h1>
          <Facts of={[title.year, film && details?.minutes ? t.minutes(details.minutes) : null, details?.age != null ? t.age(details.age) : null, ...(details?.genres.slice(0, 3).map(t.Genre) ?? [])]} />
          <div className="actions">
            {film && (
              <Link to={playPath(id, undefined, started && { at: started.position })} className="button main"><Play fill="currentColor" />{started ? t.resume : t.watch}</Link>
            )}
            {!film && <NextUp id={id} watched={watched} />}
            {started && <Link to={playPath(id, undefined, { at: 0 })} className="button clear"><RotateCcw />{t.restart}</Link>}
            <button className="button clear" aria-pressed={favourite} onClick={() => void setFavourite(profile.id, id, !favourite)}>
              {favourite ? <Check /> : <Plus />}{favourite ? t.inList : t.addToList}
            </button>
            {film && versions.length > 1 && <button className="button clear" onClick={() => setChoosing(true)}><Layers />{t.chooseVersion}</button>}
          </div>
          {started && <div className="title-progress"><div className="bar"><span style={{ width: `${(started.position / started.duration) * 100}%` }} /></div><span className="quiet">{t.left(t.minutes(Math.ceil((started.duration - started.position) / 60)))}</span></div>}
          {!details ? <div className="skeleton title-plot-waiting" /> : details.plot && <p className="title-plot">{details.plot}</p>}
          {details && (details.director || details.cast.length > 0) && (
            <dl className="people">
              {details.director && <><dt>{t.directedBy}</dt><dd><Person name={details.director} /></dd></>}
              {details.cast.length > 0 && <><dt>{t.cast}</dt><dd>{details.cast.slice(0, 6).map((name) => <Person key={name} name={name} />)}</dd></>}
            </dl>
          )}
        </div>
      </div>
      {!film && <Episodes id={id} watched={watched} />}
      {similar.length > 0 && <Row title={t.similar}>{similar.map((x) => <li key={x.id}><Card title={x} /></li>)}</Row>}
      {choosing && <Versions id={id} versions={versions} at={started?.position} close={() => setChoosing(false)} />}
    </article>
  )
}

/** Leads to what else this person made. */
function Person({ name }: { name: string }) {
  return <Link to={`/search?${new URLSearchParams({ q: name })}`} viewTransition className="person">{name}</Link>
}

/** The episode someone should press "Watch" for. */
function upNext(episodes: Episode[], watched: Watch[]): { episode: Episode; at: number } | undefined {
  const seen = new Map(watched.map((w) => [`${w.season}.${w.number}`, w]))
  const last = episodes.findLastIndex((e) => seen.has(`${e.season}.${e.number}`))
  const current = episodes[last]
  const watch = current && seen.get(`${current.season}.${current.number}`)
  if (current && watch && !finished(watch)) return { episode: current, at: watch.position }
  const episode = episodes[last + 1] ?? (last < 0 ? undefined : episodes[0])
  // Extras are not where a series starts.
  const start = last < 0 ? (episodes.find((e) => e.season > 0) ?? episode) : episode
  return start && { episode: start, at: 0 }
}

function NextUp({ id, watched }: { id: string; watched: Watch[] }) {
  const t = useSpeech()
  const { profile } = useMe()
  const episodes = useQuery(queries.episodes(profile.id, id))
  const next = episodes.data && upNext(episodes.data, watched)
  if (!next) return episodes.isPending ? <span className="button main" aria-hidden="true" style={{ minWidth: '12rem', opacity: 0.4 }} /> : null
  const { season, number } = next.episode
  return (
    <Link to={playPath(id, next.episode, { at: next.at })} className="button main">
      <Play fill="currentColor" />{next.at > 0 ? t.resume : t.watch}
      {watched.length > 0 && ` ${t.season(season).toLocaleLowerCase(t.language)}, ${t.episode(number).toLocaleLowerCase(t.language)}`}
    </Link>
  )
}

function Episodes({ id, watched }: { id: string; watched: Watch[] }) {
  const t = useSpeech()
  const { profile } = useMe()
  const episodes = useQuery(queries.episodes(profile.id, id))
  const [chosen, setChosen] = useState<number>()
  if (episodes.isError || episodes.data?.length === 0) return <Failed title={t.noEpisodes} retry={() => void episodes.refetch()} />
  if (!episodes.data) return <div className="episodes"><div className="skeleton" style={{ height: '8rem' }} /></div>
  // Extras last.
  const seasons = [...new Set(episodes.data.map((e) => e.season))].sort((a, b) => (a || 1e6) - (b || 1e6))
  const season = chosen ?? upNext(episodes.data, watched)?.episode.season ?? seasons[0]!
  return (
    <section className="episodes" aria-label={t.episodes}>
      <h2>{t.episodes}</h2>
      {seasons.length > 1 && <Choices of={seasons.map((s) => ({ id: String(s), text: t.season(s) }))} value={String(season)} choose={(s) => setChosen(Number(s))} label={t.episodes} />}
      <ol key={season}>
        {episodes.data.filter((e) => e.season === season).map((e) => {
          const watch = watched.find((w) => w.season === e.season && w.number === e.number)
          return (
            <li key={e.number}>
              <Link to={playPath(id, e, watch && !finished(watch) ? { at: watch.position } : {})} className="episode">
                <span className="tile-picture">
                  <Picture src={sized(e.image, 'w500')} />
                  <span className="tile-play"><Play fill="currentColor" aria-hidden="true" /></span>
                  {watch && <span className="bar"><span style={{ width: `${finished(watch) ? 100 : (watch.position / watch.duration) * 100}%` }} /></span>}
                </span>
                <span className="episode-text">
                  <span className="episode-name">{e.name ? `${e.number}. ${e.name}` : t.episode(e.number)}</span>
                  {!!e.minutes && <span className="quiet">{t.minutes(e.minutes)}</span>}
                  {e.plot && <span className="episode-plot">{e.plot}</span>}
                </span>
              </Link>
            </li>
          )
        })}
      </ol>
    </section>
  )
}

/** `home` and `alone`: what goes without saying. */
function describe(v: Version, t: Speech, home: string, alone: boolean): { name: string; more: string } {
  const quality = QUALITY[v.quality ?? 'sd']
  const colours = v.hdr === 'dolby-vision' ? 'Dolby Vision' : v.hdr ? `HDR, ${t.cinemaColours}` : null
  const language = v.multi_audio ? t.severalLanguages : v.subtitled ? t.original : v.market && v.market !== home ? t.market(v.market) : null
  return { name: [quality, colours].filter(Boolean).join(', '), more: [language, !alone && v.source].filter(Boolean).join(', ') }
}

function Versions({ id, versions, at, close }: { id: string; versions: Version[]; at?: number; close: () => void }) {
  const t = useSpeech()
  const { profile } = useMe()
  const alone = new Set(versions.map((v) => v.source)).size === 1
  const words = (v: Version) => describe(v, t, profile.market, alone)
  const sure = versions.filter((v) => !v.doubt)
  // The same words twice would not help anyone choose.
  const different = [...Map.groupBy(sure.length > 0 ? sure : versions, (v) => Object.values(words(v)).join()).values()].map((g) => g[0]!)
  return (
    <Sheet title={t.chooseVersion} close={close}>
      <p className="quiet">{t.chooseVersionHint}</p>
      <ul className="options">
        <li><Link to={playPath(id, undefined, { at })} className="option"><span>{t.automatic}</span><span className="quiet">{t.automaticHint}</span></Link></li>
        {different.map((v) => {
          const d = words(v)
          return <li key={v.id}><Link to={playPath(id, undefined, { version: v.id, at })} className="option"><span>{d.name}</span><span className="quiet">{d.more}</span></Link></li>
        })}
      </ul>
    </Sheet>
  )
}
