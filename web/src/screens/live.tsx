import { useQuery } from '@tanstack/react-query'
import { Star, Tv } from 'lucide-react'
import { useMemo } from 'react'
import { Link, useSearchParams } from 'react-router'
import { queries, setFavourite, type Channel } from '../api'
import { useMe, useSpeech } from '../me'
import { Choices, Failed, Logo, Message, playPath } from '../parts'
import { OnAir } from './home'

const TOPICS = ['general', 'news', 'sport', 'movies', 'kids', 'documentary', 'entertainment', 'music', 'nonstop', 'other']

export function Live() {
  const t = useSpeech()
  const { profile } = useMe()
  const [query, setQuery] = useSearchParams()
  const change = (key: string, value: string) => setQuery((q) => { q.set(key, value); return q }, { replace: true })
  const market = query.get('country') ?? profile.market
  const markets = useQuery(queries.markets())
  const places = markets.data?.filter((m) => m.titles > 0 || m.id === market) ?? []
  const events = query.get('topic') === 'events'
  const normal = useQuery(queries.channels(profile.id, market, false))
  const special = useQuery({ ...queries.channels(profile.id, market, true), enabled: normal.isSuccess })

  const byTopic = useMemo(() => {
    const groups = Map.groupBy(normal.data ?? [], (c) => c.topic ?? 'other')
    const favourites = normal.data?.filter((c) => c.favourite) ?? []
    if (favourites.length > 0) groups.set('favourites', favourites)
    return groups
  }, [normal.data])

  const topics = ['favourites', ...TOPICS].filter((x) => byTopic.has(x))
  const wanted = query.get('topic')
  const topic = events ? 'events' : wanted && topics.includes(wanted) ? wanted : (topics[0] ?? 'general')
  const choices = topics.map((id) => ({ id, text: id === 'favourites' ? t.favourites : t.Genre(id) }))
  if (special.data?.length) choices.push({ id: 'events', text: t.events })
  const channels = events ? special : normal
  const shown = events ? (special.data ?? []) : (byTopic.get(topic) ?? [])

  return (
    <div className="page">
      <div className="page-top">
        <h1>{t.live}</h1>
        {places.length > 1 && (
          <label className="inline-field">
            <span>{t.country}</span>
            <select className="input" value={market} onChange={(e) => change('country', e.target.value)}>
              {places.map((m) => <option key={m.id} value={m.id}>{t.market(m.id)}</option>)}
            </select>
          </label>
        )}
      </div>
      {choices.length > 1 && <Choices of={choices} value={topic} choose={(id) => change('topic', id)} label={t.channels} />}
      {events && <p className="quiet page-hint">{t.eventsHint}</p>}
      {channels.isError ? (
        <Failed retry={() => void channels.refetch()} />
      ) : !channels.data ? (
        <ul className="channels" aria-hidden="true">{Array.from({ length: 12 }, (_, i) => <li key={i} className="skeleton channel-row" />)}</ul>
      ) : shown.length === 0 ? (
        <Message icon={<Tv />} title={t.noChannels}><p className="quiet">{t.noChannelsHint}</p></Message>
      ) : (
        <ul className="channels" key={topic}>{shown.map((c) => <ChannelRow key={c.title.id} channel={c} />)}</ul>
      )}
    </div>
  )
}

function ChannelRow({ channel: { title, now, next, favourite } }: { channel: Channel }) {
  const t = useSpeech()
  const { profile } = useMe()
  return (
    <li className="channel-row">
      <Link to={playPath(title.id)} className="channel-link">
        <Logo id={title.id} name={title.name} profile={profile.id} image={title.image} />
        <span className="channel-text">
          <span className="channel-name">{title.name}</span>
          {now ? (
            <>
              <span className="channel-now">{now.title}</span>
              <span className="channel-time numbers">{t.time(now.start)}<OnAir now={now} />{t.time(now.stop)}</span>
            </>
          ) : (
            !title.event && <span className="channel-now quiet">{t.noGuide}</span>
          )}
          {next && <span className="channel-next"><span className="numbers">{t.time(next.start)}</span> {next.title}</span>}
        </span>
      </Link>
      <button className="button plain round star" aria-pressed={favourite} onClick={() => void setFavourite(profile.id, title.id, !favourite)} aria-label={`${favourite ? t.removeFavourite : t.addFavourite}: ${title.name}`} title={favourite ? t.removeFavourite : t.addFavourite}>
        <Star fill={favourite ? 'currentColor' : 'none'} />
      </button>
    </li>
  )
}
