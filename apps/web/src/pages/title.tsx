import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Check, ChevronDown, Languages, Play, Plus, RotateCcw } from 'lucide-react'
import { useEffect, useState } from 'react'
import { Link, useParams } from 'react-router'
import { type Episode, queries, setFavourite, type Title, type Version, type Watch } from '../api'
import { useSession } from '../app/session'
import { useAmbientLight } from '../components/ambient-background'
import { BackButton } from '../components/back-button'
import { Card } from '../components/card'
import { Choices } from '../components/choices'
import { Facts } from '../components/facts'
import { Failed } from '../components/message'
import { Picture, PlatformLogo } from '../components/picture'
import { Row } from '../components/row'
import { Sheet } from '../components/sheet'
import { Swap } from '../components/swap'
import { loadPlayer } from '../features/player'
import { type I18n, useI18n } from '../i18n'
import { sized } from '../lib/images'
import { platformPath, playPath } from '../lib/paths'
import { QUALITY } from '../lib/quality'
import { NotFound } from './not-found'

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
    return cache
      .getQueryCache()
      .getAll()
      .map((q) => look(q.state.data))
      .find(Boolean)
  })
  return known
}

export function TitlePage() {
  const { id = '' } = useParams()
  // A new page for each title, not the old one with new content.
  return <OneTitle key={id} id={id} />
}

function OneTitle({ id }: { id: string }) {
  const t = useI18n()
  const { profile } = useSession()
  const page = useQuery(queries.title(profile.id, id))
  const similar = useQuery(queries.similar(profile.id, id)).data ?? []
  const known = useKnownTitle(id)
  const [choosing, setChoosing] = useState(false)
  useEffect(() => void loadPlayer(), [])
  useAmbientLight(sized((page.data?.title ?? known)?.image, 'w342'))
  if (page.isError)
    return page.error.message === '404' ? (
      <NotFound />
    ) : (
      <div className="page">
        <Failed retry={() => void page.refetch()} />
      </div>
    )
  const title = page.data?.title ?? known
  if (!title) return <div className="page" />
  const { details, versions = [], platforms = [], complete = false, favourite = false, watched = [] } = page.data ?? {}
  const film = title.kind === 'movie'
  const started = film ? watched.find((w) => w.position > 30 && !finished(w)) : undefined

  return (
    <article className="title">
      <div className="title-back" aria-hidden="true">
        {details?.backdrop && <img src={sized(details.backdrop, 'w1280')} alt="" />}
      </div>
      <div className="title-in">
        <BackButton to="/" />
        <Picture src={sized(title.image, 'w342')} className="poster" style={{ viewTransitionName: 'poster' }} eager />
        <div className="title-text">
          <h1>{title.name}</h1>
          <div className="title-facts">
            <Facts
              of={[
                title.year,
                film && details?.minutes ? t.minutes(details.minutes) : null,
                details?.age != null ? t.age(details.age) : null,
                ...(details?.genres.slice(0, 3).map(t.genre) ?? []),
              ]}
            />
            <Marks versions={versions} waiting={!complete} />
          </div>
          <div className="actions">
            {film && (
              <Link to={playPath(id, undefined, started && { at: started.position })} className="button main">
                <Play fill="currentColor" />
                {started ? t.resume : t.watch}
              </Link>
            )}
            {!film && <NextUp id={id} watched={watched} />}
            <div className="title-more">
              {started && (
                <Link to={playPath(id, undefined, { at: 0 })} className="button clear">
                  <RotateCcw />
                  {t.fromStart}
                </Link>
              )}
              <button
                className="button clear"
                aria-pressed={favourite}
                onClick={() => void setFavourite(profile.id, id, !favourite)}
              >
                <Swap of={String(favourite)}>{favourite ? <Check /> : <Plus />}</Swap>
                {favourite ? t.inList : t.addToList}
              </button>
              {film && versions.length > 1 && (
                <button className="button clear" onClick={() => setChoosing(true)}>
                  <Languages />
                  {t.languageAndQuality}
                </button>
              )}
            </div>
          </div>
          {started && (
            <div className="title-progress">
              <div className="bar">
                <span style={{ width: `${(started.position / started.duration) * 100}%` }} />
              </div>
              <span className="quiet">{t.left(Math.ceil((started.duration - started.position) / 60))}</span>
            </div>
          )}
          {!details ? (
            <div className="skeleton title-plot-waiting" />
          ) : (
            details.plot && <p className="title-plot">{details.plot}</p>
          )}
          {details && (details.director || details.cast.length > 0 || platforms.length > 0) && (
            <dl className="people">
              {details.director && (
                <>
                  <dt>{t.directedBy}</dt>
                  <dd>
                    <Person name={details.director} />
                  </dd>
                </>
              )}
              {details.cast.length > 0 && (
                <>
                  <dt>{t.cast}</dt>
                  <dd>
                    {details.cast.slice(0, 6).map((name) => (
                      <Person key={name} name={name} />
                    ))}
                  </dd>
                </>
              )}
              {platforms.length > 0 && (
                <>
                  <dt>{platforms.length > 1 ? t.platforms : t.platform}</dt>
                  <dd>
                    {platforms.map((p) => (
                      <Link key={p.id} to={platformPath(p.id)} className="person with-logo">
                        <PlatformLogo platform={p} eager />
                        {p.name}
                      </Link>
                    ))}
                  </dd>
                </>
              )}
            </dl>
          )}
        </div>
      </div>
      {!film && <Episodes id={id} watched={watched} />}
      {similar.length > 0 && (
        <Row title={t.similar}>
          {similar.map((x) => (
            <li key={x.id}>
              <Card title={x} />
            </li>
          ))}
        </Row>
      )}
      {choosing && <Versions id={id} versions={versions} at={started?.position} close={() => setChoosing(false)} />}
    </article>
  )
}

/** Leads to what else this person made. */
function Person({ name }: { name: string }) {
  return (
    <Link to={`/search?${new URLSearchParams({ q: name })}`} className="person">
      {name}
    </Link>
  )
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
  const t = useI18n()
  const { profile } = useSession()
  const episodes = useQuery(queries.episodes(profile.id, id))
  const next = episodes.data && upNext(episodes.data.episodes, watched)
  if (!next)
    return episodes.isPending || !episodes.data?.complete ? (
      <span className="button main" aria-hidden="true" style={{ minWidth: '12rem', opacity: 0.4 }} />
    ) : null
  const { season, number } = next.episode
  return (
    <Link to={playPath(id, next.episode, { at: next.at })} className="button main">
      <Play fill="currentColor" />
      {next.at > 0 ? t.resume : t.watch}
      {watched.length > 0 && ` ${t.episodeShort(season, number)}`}
    </Link>
  )
}

function Episodes({ id, watched }: { id: string; watched: Watch[] }) {
  const t = useI18n()
  const { profile } = useSession()
  const episodes = useQuery(queries.episodes(profile.id, id))
  const [chosen, setChosen] = useState<number>()
  const all = episodes.data?.episodes ?? []
  if (episodes.isError || (episodes.data?.complete && all.length === 0))
    return <Failed title={t.noEpisodes} retry={() => void episodes.refetch()} />
  if (all.length === 0)
    return (
      <div className="episodes">
        <div className="skeleton" style={{ height: '8rem' }} />
      </div>
    )
  // Extras last.
  const seasons = [...new Set(all.map((e) => e.season))].sort((a, b) => (a || 1e6) - (b || 1e6))
  const season = chosen ?? upNext(all, watched)?.episode.season ?? seasons[0]!
  return (
    <section className="episodes" aria-label={t.episodes}>
      <h2>{t.episodes}</h2>
      {seasons.length > 1 && (
        <Choices
          of={seasons.map((s) => ({ id: String(s), text: t.season(s) }))}
          value={String(season)}
          choose={(s) => setChosen(Number(s))}
          label={t.episodes}
        />
      )}
      <ol key={season}>
        {all
          .filter((e) => e.season === season)
          .map((e) => {
            const watch = watched.find((w) => w.season === e.season && w.number === e.number)
            return (
              <li key={e.number}>
                <Link to={playPath(id, e, watch && !finished(watch) ? { at: watch.position } : {})} className="episode">
                  <span className="still">
                    <Picture src={sized(e.image, 'w500')} />
                    <span className="still-play">
                      <Play fill="currentColor" aria-hidden="true" />
                    </span>
                    {watch && (
                      <span className="bar">
                        <span
                          style={{ width: `${finished(watch) ? 100 : (watch.position / watch.duration) * 100}%` }}
                        />
                      </span>
                    )}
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
const CODECS: Record<string, string> = {
  h264: 'H.264',
  hevc: 'HEVC',
  av1: 'AV1',
  vp9: 'VP9',
  mpeg4: 'MPEG-4',
  mpeg2video: 'MPEG-2',
}

const codec = (v: Version) => v.video_codec && (CODECS[v.video_codec] ?? v.video_codec.toUpperCase())
const channels = (n: number, t: I18n) => (n > 2 ? `${n - 1}.1` : t.stereo)

/** Those that were not found to be something else. */
function sureOf(versions: Version[]) {
  const sure = versions.filter((v) => !v.doubt)
  return sure.length > 0 ? sure : versions
}

/** The best picture and sound there is, in the language of the person if possible. */
function Marks({ versions, waiting }: { versions: Version[]; waiting: boolean }) {
  const t = useI18n()
  const { profile } = useSession()
  const sure = sureOf(versions)
  const mine = sure.filter((v) => v.quality && (v.market === profile.market || v.multi_audio))
  const known = mine.length > 0 ? mine : sure.filter((v) => v.quality)
  const quality = (Object.keys(QUALITY) as (keyof typeof QUALITY)[]).find((q) => known.some((v) => v.quality === q))
  if (!quality) return waiting ? <div className="skeleton marks-waiting" /> : null
  const best = known.filter((v) => v.quality === quality)
  const hdr = (Object.keys(HDR) as (keyof typeof HDR)[]).find((h) => best.some((v) => v.hdr === h))
  const sound = Math.max(...best.map((v) => v.audio_channels ?? 0))
  const marks = [QUALITY[quality], hdr && HDR[hdr], sound > 0 && channels(sound, t)].filter(Boolean)
  return (
    <ul className="marks" aria-label={t.quality}>
      {marks.map((m) => (
        <li key={String(m)} className="mark-of">
          {m}
        </li>
      ))}
    </ul>
  )
}

/** What a person hears in it, in one word. */
function heardIn(v: Version, t: I18n, home: string) {
  const { languages = [] } = v
  if (languages?.length) return t.spoken(languages.includes(t.language) ? t.language : languages[0]!)
  if (v.multi_audio) return t.tongue(home)
  if (v.subtitled && v.market === home) return t.original
  return v.market ? t.tongue(v.market) : t.otherVersion
}

/** For who asks what is behind a name. `alone`: the only source. */
const inDetail = (v: Version, t: I18n, alone: boolean) =>
  [
    v.hdr && HDR[v.hdr],
    (v.multi_audio || (v.languages?.length ?? 0) > 1) && t.severalLanguages,
    v.audio_channels && channels(v.audio_channels, t),
    codec(v),
    v.kbps && t.rate(v.kbps),
    !alone && v.source,
  ]
    .filter(Boolean)
    .join(', ')

/** Two questions that anyone can answer: which language, then which quality. A
    film often has several files for the same answer: the best one stands for
    them, and the others are there for when it does not work. */
function Versions({ id, versions, at, close }: { id: string; versions: Version[]; at?: number; close: () => void }) {
  const t = useI18n()
  const { profile } = useSession()
  const alone = new Set(versions.map((v) => v.source)).size === 1
  const mine = t.tongue(profile.market)
  const heard = Map.groupBy(sureOf(versions), (v) => heardIn(v, t, profile.market))
  const near = (language: string) => (language === mine ? 0 : language === t.original ? 1 : 2)
  const languages = [...heard.keys()].sort((a, b) => near(a) - near(b))
  const [language, setLanguage] = useState(languages[0]!)
  const qualities = [...Map.groupBy(heard.get(language) ?? [], (v) => v.quality ?? undefined)]
  return (
    <Sheet title={t.languageAndQuality} close={close}>
      {languages.length > 1 && (
        <Choices
          className="heard"
          of={languages.map((l) => ({ id: l, text: l }))}
          value={language}
          choose={setLanguage}
          label={t.languageLabel}
        />
      )}
      <ul className="versions">
        {qualities.map(([quality, same]) => (
          <Same
            key={`${language} ${quality}`}
            id={id}
            at={at}
            versions={same}
            detail={(v) => inDetail(v, t, alone)}
            name={quality ? QUALITY[quality] : qualities.length > 1 ? t.otherVersion : t.watch}
          />
        ))}
      </ul>
    </Sheet>
  )
}

/** The files behind one answer. */
function Same({
  id,
  at,
  versions,
  name,
  detail,
}: {
  id: string
  at?: number
  versions: Version[]
  name: string
  detail: (v: Version) => string
}) {
  const t = useI18n()
  const [all, setAll] = useState(false)
  const others = versions.length - 1
  return (
    <>
      {(all ? versions : versions.slice(0, 1)).map((v, i) => (
        <li key={v.id}>
          <Link to={playPath(id, undefined, { version: v.id, at })} className="version">
            <span>
              <strong>{i > 0 ? `${name}, ${t.nthVersion(i + 1).toLocaleLowerCase(t.language)}` : name}</strong>
              {detail(v) && <span className="quiet">{detail(v)}</span>}
            </span>
            <Play fill="currentColor" aria-hidden="true" />
          </Link>
        </li>
      ))}
      {others > 0 && !all && (
        <li>
          <button className="version-others" onClick={() => setAll(true)}>
            <ChevronDown aria-hidden="true" />
            {t.others(others, versions[0]?.quality ? name : undefined)}
          </button>
        </li>
      )}
    </>
  )
}
