import { useQuery } from '@tanstack/react-query'
import { CalendarDays, Star, Tv } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import { type Channel, type Programme, queries, setFavourite } from '../api'
import { useSession } from '../app/session'
import { Choices } from '../components/choices'
import { Failed, Message } from '../components/message'
import { ChannelLogo } from '../components/picture'
import { Pick } from '../components/sheet'
import { Swap } from '../components/swap'
import { eveningOf, OnAir, ProgrammeSheet } from '../features/guide/programme'
import { useI18n } from '../i18n'
import { present } from '../lib/clock'
import { channelPath, playPath } from '../lib/paths'

const TOPICS = [
  'general',
  'news',
  'sport',
  'movies',
  'kids',
  'animation',
  'documentary',
  'entertainment',
  'music',
  'nonstop',
  'other',
]

export function Live() {
  const t = useI18n()
  const { profile } = useSession()
  const [query, setQuery] = useSearchParams()
  const change = (key: string, value: string) =>
    setQuery(
      (q) => {
        q.set(key, value)
        return q
      },
      { replace: true },
    )
  const market = query.get('country') ?? profile.market
  const markets = useQuery(queries.markets())
  const places = markets.data?.filter((m) => m.titles > 0 || m.id === market) ?? []
  places.sort((a, b) => Number(a.id === 'other') - Number(b.id === 'other'))
  const tonight = query.get('when') === 'tonight'
  const events = !tonight && query.get('topic') === 'events'
  const normal = useQuery(queries.channels(profile.id, market, false))
  const special = useQuery({ ...queries.channels(profile.id, market, true), enabled: normal.isSuccess })

  const [open, setOpen] = useState<{ channel: Channel; programme: Programme }>()
  const evening = useQuery({ ...queries.evening(profile.id, market, eveningOf(present())), enabled: tonight })

  const byTopic = useMemo(() => {
    const all = (normal.data ?? []).filter((c) => !tonight || evening.data?.[c.title.id])
    const groups = Map.groupBy(all, (c) => c.topic ?? 'other')
    const favourites = all.filter((c) => c.favourite)
    if (favourites.length > 0) groups.set('favourites', favourites)
    return groups
  }, [normal.data, tonight, evening.data])

  const topics = ['favourites', ...TOPICS].filter((x) => byTopic.has(x))
  const wanted = query.get('topic')
  const topic = events ? 'events' : wanted && topics.includes(wanted) ? wanted : (topics[0] ?? 'general')
  const choices = topics.map((id) => ({ id, text: id === 'favourites' ? t.favourites : t.genre(id) }))
  if (!tonight && special.data?.length) choices.push({ id: 'events', text: t.events })
  const channels = events ? special : tonight && !evening.data ? evening : normal
  const shown = events ? (special.data ?? []) : (byTopic.get(topic) ?? [])

  return (
    <div className="page">
      <div className="page-top">
        <h1>{t.live}</h1>
        <Choices
          className="switch"
          of={[
            { id: 'now', text: t.now },
            { id: 'tonight', text: t.tonight },
          ]}
          value={tonight ? 'tonight' : 'now'}
          choose={(id) => change('when', id)}
          label={t.guide}
        />
        {places.length > 1 && (
          <Pick
            label={t.country}
            of={places.map((m) => ({ id: m.id, text: t.market(m.id) }))}
            value={market}
            choose={(id) => change('country', id)}
          />
        )}
      </div>
      {choices.length > 1 && (
        <Choices of={choices} value={topic} choose={(id) => change('topic', id)} label={t.channels} />
      )}
      {channels.isError ? (
        <Failed retry={() => void channels.refetch()} />
      ) : !channels.data ? (
        <ul className="channels" aria-hidden="true">
          {Array.from({ length: 12 }, (_, i) => (
            <li key={i} className="skeleton channel-row" />
          ))}
        </ul>
      ) : shown.length === 0 && tonight ? (
        <Message icon={<Tv />} title={t.nothingTonight} />
      ) : shown.length === 0 ? (
        <Message icon={<Tv />} title={t.noChannels} />
      ) : (
        <ul className="channels" key={`${topic} ${tonight}`}>
          {shown.map((c) =>
            tonight ? (
              <EveningRow
                key={c.title.id}
                channel={c}
                programmes={evening.data![c.title.id]!}
                open={(programme) => setOpen({ channel: c, programme })}
              />
            ) : (
              <ChannelRow key={c.title.id} channel={c} />
            ),
          )}
        </ul>
      )}
      {open && (
        <ProgrammeSheet
          channel={open.channel.title}
          replayDays={open.channel.replay_days}
          programme={open.programme}
          close={() => setOpen(undefined)}
        />
      )}
    </div>
  )
}

function ChannelRow({ channel: { title, now, next, favourite } }: { channel: Channel }) {
  const t = useI18n()
  const { profile } = useSession()
  return (
    <li className="channel-row">
      <Link to={playPath(title.id)} className="channel-link">
        <ChannelLogo id={title.id} name={title.name} profile={profile.id} image={title.image} />
        <span className="channel-text">
          <span className="channel-name">{title.name}</span>
          {now ? (
            <>
              <span className="channel-now">{now.title}</span>
              <span className="channel-time">
                {t.time(now.start)}
                <OnAir now={now} />
                {t.time(now.stop)}
              </span>
            </>
          ) : (
            !title.event && <span className="channel-now quiet">{t.noGuide}</span>
          )}
          {next && (
            <span className="channel-next">
              {t.time(next.start)} {next.title}
            </span>
          )}
        </span>
      </Link>
      <div className="channel-more">
        {title.guide && (
          <Link
            to={channelPath(title.id)}
            className="button plain round"
            aria-label={`${t.guide}: ${title.name}`}
            title={t.guide}
          >
            <CalendarDays />
          </Link>
        )}
        <button
          className="button plain round star"
          aria-pressed={favourite}
          onClick={() => void setFavourite(profile.id, title.id, !favourite)}
          aria-label={`${favourite ? t.removeFavourite : t.addFavourite}: ${title.name}`}
          title={favourite ? t.removeFavourite : t.addFavourite}
        >
          <Swap of={String(favourite)}>
            <Star fill={favourite ? 'currentColor' : 'none'} />
          </Swap>
        </button>
      </div>
    </li>
  )
}

/** The one or two long programmes of a channel's evening. */
function EveningRow({
  channel: { title },
  programmes,
  open,
}: {
  channel: Channel
  programmes: Programme[]
  open: (p: Programme) => void
}) {
  const t = useI18n()
  const { profile } = useSession()
  return (
    <li className="evening-row">
      <Link to={channelPath(title.id)} aria-label={`${t.guide}: ${title.name}`}>
        <ChannelLogo id={title.id} name={title.name} profile={profile.id} image={title.image} />
      </Link>
      <div>
        <p className="channel-name">{title.name}</p>
        {programmes.map((p) => (
          <button key={p.start} className="evening-programme" onClick={() => open(p)}>
            <span>{t.time(p.start)}</span>
            <span>{p.title}</span>
          </button>
        ))}
      </div>
    </li>
  )
}
