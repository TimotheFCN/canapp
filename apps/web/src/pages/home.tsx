import { useQuery } from '@tanstack/react-query'
import { Info, Play, Sofa, X } from 'lucide-react'
import { useRef, useState } from 'react'
import { Link, useNavigate } from 'react-router'
import { api, type Channel, type Featured, type HomeRow, need, personalChanged, queries, type Resume } from '../api'
import { useSession } from '../app/session'
import { useAmbientLight } from '../components/ambient-background'
import { Card, travel } from '../components/card'
import { Facts } from '../components/facts'
import { Failed, Message } from '../components/message'
import { ChannelLogo, Picture } from '../components/picture'
import { PosterRowSkeleton, Row } from '../components/row'
import { OnAir } from '../features/guide/programme'
import { Platforms } from '../features/platforms/platforms'
import { type I18n, useI18n } from '../i18n'
import { sized } from '../lib/images'
import { playPath, titlePath } from '../lib/paths'

export function Home() {
  const t = useI18n()
  const { account, profile } = useSession()
  const home = useQuery(queries.home(profile.id))
  const mayAdd = account.kind === 'admin' || account.may_add_sources
  if (home.isError)
    return (
      <div className="page">
        <Failed retry={() => void home.refetch()} />
      </div>
    )
  if (!home.data) {
    return (
      <>
        <div className="hero" aria-hidden="true">
          <div className="hero-in">
            <div className="hero-waiting">
              <div className="skeleton" />
            </div>
          </div>
        </div>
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
          {!profile.child && <p className="quiet">{mayAdd ? t.emptyHomeHint : t.emptyHomeOthers}</p>}
          {!profile.child && mayAdd && (
            <Link to={account.kind === 'admin' ? '/admin' : '/settings'} className="button main">
              {t.addSubscription}
            </Link>
          )}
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
          {resume.map((r) => (
            <li key={r.title.id}>
              <ResumeCard resume={r} />
            </li>
          ))}
        </Row>
      )}
      {live.length > 0 && (
        <Row title={t.onNow} to="/live" className="wide">
          {live.map((c) => (
            <li key={c.title.id}>
              <OnNow channel={c} />
            </li>
          ))}
        </Row>
      )}
      {favourites.length > 0 && (
        <Row title={t.myList}>
          {favourites.map((f) => (
            <li key={f.id}>
              <Card title={f} />
            </li>
          ))}
        </Row>
      )}
      {shown.slice(0, before).map((r) => (
        <Suggestions key={keyOf(r)} row={r} />
      ))}
      <Platforms />
      {shown.slice(before).map((r) => (
        <Suggestions key={keyOf(r)} row={r} />
      ))}
    </>
  )
}

const keyOf = (r: HomeRow) => `${r.kind} ${Object.values(r.theme).join(' ')}`

function Suggestions({ row: { theme, kind, titles } }: { row: HomeRow }) {
  const t = useI18n()
  const { name, query } = described(theme, kind === 'series', t)
  const to = query && `${kind === 'series' ? '/series' : '/films'}?${new URLSearchParams(query)}`
  return (
    <Row title={name} to={to}>
      {titles.map((x) => (
        <li key={x.id}>
          <Card title={x} />
        </li>
      ))}
    </Row>
  )
}

/** The name of a row, and where the rest of it is. */
function described(
  theme: HomeRow['theme'],
  series: boolean,
  t: I18n,
): { name: string; query?: Record<string, string> } {
  switch (theme.id) {
    case 'for-you':
      return { name: t.forYou }
    case 'because':
      return { name: t.because(theme.name) }
    case 'popular':
      return { name: series ? t.popularSeries : t.popularFilms, query: { sort: 'popular' } }
    case 'new':
      return { name: series ? t.newSeries : t.newFilms, query: { sort: 'recent' } }
    case 'genre':
      return { name: t.genreRow(theme.genre, series), query: { genre: theme.genre } }
  }
}

/** What is worth watching. A computer shows the picture of one, and the posters
    of the others beside it; a phone has the posters pass under the finger. */
function Hero({ featured }: { featured: Featured[] }) {
  const t = useI18n()
  const go = useNavigate()
  const [index, setIndex] = useState(0)
  const list = useRef<HTMLUListElement>(null)
  const { title, details } = featured[index] ?? featured[0]!
  const to = titlePath(title.id)
  const leave = () => {
    const li = list.current!.children[index]
    if (li) travel(li)
  }
  useAmbientLight(sized(details.backdrop, 'w300'))
  // The one before stays under the one that comes up.
  const picture = sized(details.backdrop, 'w1280')
  const [pictures, setPictures] = useState([picture])
  if (pictures.at(-1) !== picture) setPictures([...pictures.filter((p) => p !== picture).slice(-1), picture])
  const facts = [
    title.year,
    details.minutes && title.kind === 'movie' ? t.minutes(details.minutes) : null,
    ...details.genres.slice(0, 2).map(t.genre),
  ]

  const passing = () => {
    const ul = list.current!
    if (ul.scrollWidth <= ul.clientWidth + 1) return
    const middle = ul.scrollLeft + ul.clientWidth / 2
    const far = [...ul.children].map((li) =>
      Math.abs((li as HTMLElement).offsetLeft + (li as HTMLElement).offsetWidth / 2 - middle),
    )
    setIndex(far.indexOf(Math.min(...far)))
  }
  const press = (i: number) => {
    if (i === index) {
      leave()
      return void go(to, { viewTransition: true })
    }
    const ul = list.current!
    if (ul.scrollWidth <= ul.clientWidth + 1) return setIndex(i)
    const li = ul.children[i] as HTMLElement
    ul.scrollTo({ left: li.offsetLeft + li.offsetWidth / 2 - ul.clientWidth / 2, behavior: 'smooth' })
  }
  return (
    <section className="hero" aria-label={title.name}>
      <div className="hero-picture">
        {pictures.map((src) => (
          <img key={src} src={src} alt="" loading="lazy" fetchPriority="high" />
        ))}
      </div>
      <div className="hero-in">
        <ul className="hero-posters" ref={list} onScroll={passing}>
          {featured.map((f, i) => (
            <li key={f.title.id}>
              <button
                onClick={() => press(i)}
                aria-pressed={i === index}
                aria-label={f.title.name}
                title={f.title.name}
              >
                <Picture src={sized(f.title.image, 'w500')} className="poster" eager />
              </button>
            </li>
          ))}
        </ul>
        <div key={title.id} className="hero-text">
          <h2>{title.name}</h2>
          <Facts of={facts} />
          <p className="hero-plot">{details.plot}</p>
        </div>
        {/* Always in the same place, whatever is above. */}
        <div className="actions">
          <Link
            to={title.kind === 'movie' ? playPath(title.id) : to}
            className="button main"
            viewTransition={title.kind === 'series'}
            onClick={leave}
          >
            <Play fill="currentColor" />
            {t.watch}
          </Link>
          <Link to={to} className="button clear" viewTransition onClick={leave}>
            <Info />
            {t.more}
          </Link>
        </div>
      </div>
    </section>
  )
}

function ResumeCard({ resume: { title, watch } }: { resume: Resume }) {
  const t = useI18n()
  const { profile } = useSession()
  const left = Math.ceil((watch.duration - watch.position) / 60)
  const more = [
    watch.number > 0 && `${t.season(watch.season)}, ${t.episode(watch.number).toLocaleLowerCase()}`,
    t.left(left),
  ]
    .filter(Boolean)
    .join(', ')
  const forget = async () => {
    await need(api.DELETE('/api/progress', { params: { query: { profile: profile.id, id: title.id } } }))
    personalChanged()
  }
  return (
    <div className="wide-card">
      <Link to={playPath(title.id, watch, { at: watch.position })} className="card">
        <span className="still">
          <Picture src={sized(title.wide ?? title.image, 'w500')} name={title.name} />
          <span className="still-play">
            <Play fill="currentColor" aria-hidden="true" />
          </span>
          <span className="bar">
            <span style={{ width: `${(watch.position / watch.duration) * 100}%` }} />
          </span>
        </span>
        <span className="card-name">{title.name}</span>
        <span className="card-more">{more}</span>
      </Link>
      <button
        className="wide-card-remove"
        onClick={() => void forget()}
        aria-label={`${t.remove} ${title.name}`}
        title={t.remove}
      >
        <X />
      </button>
    </div>
  )
}

function OnNow({ channel: { title, now } }: { channel: Channel }) {
  const t = useI18n()
  const { profile } = useSession()
  return (
    <Link to={playPath(title.id)} className="card">
      <span className="still">
        <ChannelLogo id={title.id} name={title.name} profile={profile.id} image={title.image} />
        {now && <OnAir now={now} />}
      </span>
      <span className="card-name">{now?.title ?? title.name}</span>
      <span className="card-more">{now ? `${title.name}, ${t.until(t.time(now.stop))}` : t.noGuide}</span>
    </Link>
  )
}
