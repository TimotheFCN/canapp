import { useQuery } from '@tanstack/react-query'
import { Info, Play, Sofa, X } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useState } from 'react'
import { Link } from 'react-router'
import { api, need, personalChanged, queries, type Channel, type Resume } from '../api'
import { useMe, useSpeech } from '../me'
import type { Speech } from '../i18n'
import { Card, Failed, Logo, Message, Picture, playPath, PosterRowSkeleton, Row, sized, titlePath } from '../parts'
import type { components } from '../api-types'
import { Platforms } from '../platforms'
import { OnAir } from '../programme'

type Featured = components['schemas']['Featured']
type HomeRow = components['schemas']['Row']

export function Home() {
  const t = useSpeech()
  const { account, profile } = useMe()
  const home = useQuery(queries.home(profile.id))
  if (home.isError) return <div className="page"><Failed retry={() => void home.refetch()} /></div>
  if (!home.data) {
    return (
      <>
        <div className="hero" aria-hidden="true" />
        <PosterRowSkeleton />
        <PosterRowSkeleton />
      </>
    )
  }
  const { featured, resume, live, favourites, rows } = home.data
  const shown = rows.filter((r) => r.titles.length > 0)
  // The platforms come after what is popular.
  const before = shown.findLastIndex((r) => r.theme.id === 'popular') + 1
  if (shown.length === 0 && live.length === 0) {
    return (
      <div className="page">
        <Message icon={<Sofa />} title={t.emptyHome}>
          {!profile.child && <p className="quiet">{account.kind === 'admin' ? t.emptyHomeHint : t.emptyHomeOthers}</p>}
          {account.kind === 'admin' && <Link to="/admin" className="button main">{t.addSubscription}</Link>}
        </Message>
      </div>
    )
  }
  return (
    <>
      <h1 className="hidden">{t.home}</h1>
      {featured.length > 0 ? <Hero featured={featured} /> : <div className="under-top" />}
      {resume.length > 0 && (
        <Row title={t.keepWatching} className="wide">
          <AnimatePresence initial={false} mode="popLayout">
            {resume.map((r) => (
              <motion.li key={r.title.id} layout exit={{ opacity: 0, scale: 0.96 }}><ResumeCard resume={r} /></motion.li>
            ))}
          </AnimatePresence>
        </Row>
      )}
      {live.length > 0 && (
        <Row title={t.onNow} to="/live" className="wide">
          {live.map((c) => <li key={c.title.id}><OnNow channel={c} /></li>)}
        </Row>
      )}
      {favourites.length > 0 && <Row title={t.myList}>{favourites.map((f) => <li key={f.id}><Card title={f} /></li>)}</Row>}
      {shown.slice(0, before).map((r) => <Suggestions key={keyOf(r)} row={r} />)}
      <Platforms />
      {shown.slice(before).map((r) => <Suggestions key={keyOf(r)} row={r} />)}
    </>
  )
}

const keyOf = (r: HomeRow) => `${r.kind} ${Object.values(r.theme).join(' ')}`

function Suggestions({ row: { theme, kind, titles } }: { row: HomeRow }) {
  const t = useSpeech()
  const { name, query } = described(theme, kind === 'series', t)
  const to = query && `${kind === 'series' ? '/series' : '/films'}?${new URLSearchParams(query)}`
  return <Row title={name} to={to}>{titles.map((x) => <li key={x.id}><Card title={x} /></li>)}</Row>
}

/** The name of a row, and where the rest of it is. */
function described(theme: HomeRow['theme'], series: boolean, t: Speech): { name: string; query?: Record<string, string> } {
  switch (theme.id) {
    case 'for-you': return { name: t.forYou }
    case 'because': return { name: t.because(theme.name) }
    case 'popular': return { name: series ? t.popularSeries : t.popularFilms, query: { sort: 'popular' } }
    case 'new': return { name: series ? t.newSeries : t.newFilms, query: { sort: 'recent' } }
    case 'genre': return { name: (series ? t.seriesOf : t.filmsOf)(t.genre(theme.genre)), query: { genre: theme.genre } }
  }
}

function Hero({ featured }: { featured: Featured[] }) {
  const t = useSpeech()
  const [index, setIndex] = useState(0)
  const { title, details } = featured[index] ?? featured[0]!
  const facts = [title.year, details.minutes && title.kind === 'movie' ? t.minutes(details.minutes) : null, ...details.genres.slice(0, 2).map(t.Genre)]
  return (
    <section className="hero" aria-label={title.name}>
      <AnimatePresence initial={false}>
        <motion.div key={title.id} className="hero-picture" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.5 }}>
          <img src={sized(details.backdrop, 'w1280')} alt="" fetchPriority="high" />
        </motion.div>
      </AnimatePresence>
      <div className="hero-in">
        <AnimatePresence mode="popLayout" initial={false}>
          <motion.div key={title.id} className="hero-text" initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, transition: { duration: 0.12 } }} transition={{ duration: 0.3 }}>
            <h2>{title.name}</h2>
            <Facts of={facts} />
            <p className="hero-plot">{details.plot}</p>
            <div className="actions">
              <Link to={title.kind === 'movie' ? playPath(title.id) : titlePath(title.id)} className="button main" viewTransition><Play fill="currentColor" />{t.watch}</Link>
              <Link to={titlePath(title.id)} className="button clear" viewTransition><Info />{t.more}</Link>
            </div>
          </motion.div>
        </AnimatePresence>
        {featured.length > 1 && (
          <ul className="hero-others">
            {featured.map((f, i) => (
              <li key={f.title.id}>
                <button onClick={() => setIndex(i)} aria-pressed={i === index} aria-label={f.title.name} title={f.title.name}>
                  <Picture src={sized(f.details.backdrop, 'w342')} eager />
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  )
}

/** Year, length and genres, separated by space only. */
export function Facts({ of }: { of: (string | number | null | undefined)[] }) {
  return <p className="facts">{of.filter(Boolean).map((f) => <span key={f}>{f}</span>)}</p>
}

function ResumeCard({ resume: { title, watch } }: { resume: Resume }) {
  const t = useSpeech()
  const { profile } = useMe()
  const left = Math.ceil((watch.duration - watch.position) / 60)
  const more = [watch.number > 0 && `${t.season(watch.season)}, ${t.episode(watch.number).toLocaleLowerCase()}`, t.left(t.minutes(left))].filter(Boolean).join(', ')
  const forget = async () => {
    await need(api.DELETE('/api/progress', { params: { query: { profile: profile.id, id: title.id } } }))
    personalChanged()
  }
  return (
    <div className="tile">
      <Link to={playPath(title.id, watch, { at: watch.position })} className="tile-link">
        <span className="tile-picture">
          <Picture src={sized(title.wide ?? title.image, 'w500')} name={title.name} />
          <span className="tile-play"><Play fill="currentColor" aria-hidden="true" /></span>
          <span className="bar"><span style={{ width: `${(watch.position / watch.duration) * 100}%` }} /></span>
        </span>
        <span className="card-name">{title.name}</span>
        <span className="card-more">{more}</span>
      </Link>
      <button className="tile-remove" onClick={() => void forget()} aria-label={`${t.remove} ${title.name}`} title={t.remove}><X /></button>
    </div>
  )
}

function OnNow({ channel: { title, now } }: { channel: Channel }) {
  const t = useSpeech()
  const { profile } = useMe()
  return (
    <Link to={playPath(title.id)} className="tile tile-link">
      <span className="tile-picture channel">
        <Logo id={title.id} name={title.name} profile={profile.id} image={title.image} />
        {now && <OnAir now={now} />}
      </span>
      <span className="card-name">{now?.title ?? title.name}</span>
      <span className="card-more">{now ? `${title.name}, ${t.until(t.time(now.stop))}` : t.noGuide}</span>
    </Link>
  )
}
