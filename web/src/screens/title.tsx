import { useQuery, useQueryClient } from '@tanstack/react-query'
import { ArrowLeft, Check, Layers, Play, Plus, RotateCcw } from 'lucide-react'
import { useEffect, useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { queries, setFavourite, type Episode, type Title, type Version, type Watch } from '../api'
import { useMe, useSpeech } from '../me'
import { loadPlayer } from '../player'
import { Card, Choices, Failed, NotFound, Picture, PlatformLogo, platformPath, playPath, QUALITY, Row, Sheet, sized } from '../parts'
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
  const similar = useQuery(queries.similar(profile.id, id)).data ?? []
  const known = useKnownTitle(id)
  const [choosing, setChoosing] = useState(false)
  useEffect(() => void loadPlayer(), [])
  if (page.isError) return page.error.message === '404' ? <NotFound /> : <div className="page"><Failed retry={() => void page.refetch()} /></div>
  const title = page.data?.title ?? known
  if (!title) return <div className="page" />
  const { details, versions = [], platforms = [], complete = false, favourite = false, watched = [] } = page.data ?? {}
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
          <Marks versions={versions} waiting={!complete} />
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
          {details && (details.director || details.cast.length > 0 || platforms.length > 0) && (
            <dl className="people">
              {details.director && <><dt>{t.directedBy}</dt><dd><Person name={details.director} /></dd></>}
              {details.cast.length > 0 && <><dt>{t.cast}</dt><dd>{details.cast.slice(0, 6).map((name) => <Person key={name} name={name} />)}</dd></>}
              {platforms.length > 0 && (
                <>
                  <dt>{platforms.length > 1 ? t.platforms : t.platform}</dt>
                  <dd>{platforms.map((p) => <Link key={p.id} to={platformPath(p.id)} viewTransition className="person with-logo"><PlatformLogo platform={p} eager />{p.name}</Link>)}</dd>
                </>
              )}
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
  const next = episodes.data && upNext(episodes.data.episodes, watched)
  if (!next) return episodes.isPending || !episodes.data?.complete ? <span className="button main" aria-hidden="true" style={{ minWidth: '12rem', opacity: 0.4 }} /> : null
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
  const all = episodes.data?.episodes ?? []
  if (episodes.isError || (episodes.data?.complete && all.length === 0)) return <Failed title={t.noEpisodes} retry={() => void episodes.refetch()} />
  if (all.length === 0) return <div className="episodes"><div className="skeleton" style={{ height: '8rem' }} /></div>
  // Extras last.
  const seasons = [...new Set(all.map((e) => e.season))].sort((a, b) => (a || 1e6) - (b || 1e6))
  const season = chosen ?? upNext(all, watched)?.episode.season ?? seasons[0]!
  return (
    <section className="episodes" aria-label={t.episodes}>
      <h2>{t.episodes}</h2>
      {seasons.length > 1 && <Choices of={seasons.map((s) => ({ id: String(s), text: t.season(s) }))} value={String(season)} choose={(s) => setChosen(Number(s))} label={t.episodes} />}
      <ol key={season}>
        {all.filter((e) => e.season === season).map((e) => {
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

const HDR = { 'dolby-vision': 'Dolby Vision', 'hdr10-plus': 'HDR10+', hdr10: 'HDR10' }
const CODECS: Record<string, string> = { h264: 'H.264', hevc: 'HEVC', av1: 'AV1', vp9: 'VP9', mpeg4: 'MPEG-4', mpeg2video: 'MPEG-2' }

const codec = (v: Version) => v.video_codec && (CODECS[v.video_codec] ?? v.video_codec.toUpperCase())
const channels = (n: number, t: Speech) => (n > 2 ? `${n - 1}.1` : t.stereo)

/** Those that were not found to be something else. */
function sureOf(versions: Version[]) {
  const sure = versions.filter((v) => !v.doubt)
  return sure.length > 0 ? sure : versions
}

/** The best picture and sound there is, in the language of the person if possible. */
function Marks({ versions, waiting }: { versions: Version[]; waiting: boolean }) {
  const t = useSpeech()
  const { profile } = useMe()
  const sure = sureOf(versions)
  const mine = sure.filter((v) => v.quality && (v.market === profile.market || v.multi_audio))
  const known = mine.length > 0 ? mine : sure.filter((v) => v.quality)
  const quality = (Object.keys(QUALITY) as (keyof typeof QUALITY)[]).find((q) => known.some((v) => v.quality === q))
  if (!quality) return waiting ? <div className="skeleton marks-waiting" /> : null
  const best = known.filter((v) => v.quality === quality)
  const hdr = (Object.keys(HDR) as (keyof typeof HDR)[]).find((h) => best.some((v) => v.hdr === h))
  const sound = Math.max(...best.map((v) => v.audio_channels ?? 0))
  const marks = [QUALITY[quality], hdr && HDR[hdr], ...new Set(best.map(codec)), sound > 0 && channels(sound, t)].filter(Boolean)
  return <ul className="marks" aria-label={t.quality}>{marks.map((m) => <li key={String(m)}>{m}</li>)}</ul>
}

/** `home` and `alone`: what goes without saying. */
function describe(v: Version, t: Speech, home: string, alone: boolean): { name: string; more: string } {
  const picture = [v.quality ? QUALITY[v.quality] : t.unknownQuality, v.hdr && HDR[v.hdr]]
  const heard = v.languages?.length ? v.languages.slice(0, 3).map(t.spoken).join(', ') : null
  const language = heard ?? (v.multi_audio ? t.severalLanguages : v.subtitled ? t.original : v.market && v.market !== home ? t.market(v.market) : null)
  const sound = v.audio_channels ? channels(v.audio_channels, t) : null
  return { name: picture.filter(Boolean).join(', '), more: [language, codec(v), sound, v.kbps && t.rate(v.kbps), !alone && v.source].filter(Boolean).join(', ') }
}

function Versions({ id, versions, at, close }: { id: string; versions: Version[]; at?: number; close: () => void }) {
  const t = useSpeech()
  const { profile } = useMe()
  const alone = new Set(versions.map((v) => v.source)).size === 1
  const words = (v: Version) => describe(v, t, profile.market, alone)
  const mine = (v: Version) => Number(v.market === profile.market || v.multi_audio)
  const sure = sureOf(versions).toSorted((a, b) => mine(b) - mine(a))
  // The same words twice would not help anyone choose.
  const different = [...Map.groupBy(sure, (v) => Object.values(words(v)).join()).values()].map((g) => g[0]!)
  return (
    <Sheet title={t.chooseVersion} close={close}>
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
