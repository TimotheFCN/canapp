import { useQuery } from '@tanstack/react-query'
import { memo } from 'react'
import { type Channel, queries } from '../../api'
import { useSession } from '../../app/session'
import { Card } from '../../components/card'
import { Facts } from '../../components/facts'
import { People } from '../../components/people'
import { Row } from '../../components/row'
import { useI18n } from '../../i18n'
import { centre } from '../../lib/centre'
import { ChannelLink } from '../guide/channel-link'
import { Guide, type Inside } from '../guide/guide'
import { Episodes } from '../title/episodes'

/** Whether the channels are there, and not the programmes. It stays from one
    channel to the next. */
export type Zapping = [shown: boolean, show: (shown: boolean) => void]

/** Under the buttons of a phone held upright: what else there is to watch. */
export const Below = memo(function Below({
  id,
  season,
  number,
  channels,
  inside,
  zapping: [shown, show],
}: {
  id: string
  season?: number | null
  number?: number | null
  /** Those one goes through from this one. */
  channels: Channel[]
  inside: Inside
  zapping: Zapping
}) {
  const t = useI18n()
  const { profile } = useSession()
  const page = useQuery(queries.title(profile.id, id)).data
  if (!page) return null
  if (page.title.kind === 'series')
    return <Episodes id={id} watched={page.watched} current={{ season: season ?? 0, number: number ?? 0 }} />
  if (page.title.kind === 'movie') return <About id={id} />
  const list = channels.length > 1 && <Channels of={channels} current={id} />
  if (!page.title.guide) return list || null
  return <Guide id={id} inside={list ? { ...inside, instead: { name: t.channels, shown, show, list } } : inside} />
})

function Channels({ of, current }: { of: Channel[]; current: string }) {
  return (
    <ul className="player-list player-channels">
      {of.map((c) => (
        <li
          key={c.title.id}
          ref={c.title.id === current ? show : undefined}
          className="channel-row"
          aria-current={c.title.id === current || undefined}
        >
          <ChannelLink channel={c} replace />
        </li>
      ))}
    </ul>
  )
}

const show = (li: HTMLLIElement | null) => {
  if (li) centre(li)
}

function About({ id }: { id: string }) {
  const t = useI18n()
  const { profile } = useSession()
  const page = useQuery(queries.title(profile.id, id)).data
  const similar = useQuery(queries.similar(profile.id, id)).data ?? []
  if (!page) return null
  const { title, details, platforms } = page
  return (
    <div className="player-list player-about">
      <Facts
        of={[
          title.year,
          details.minutes ? t.minutes(details.minutes) : null,
          details.age != null ? t.age(details.age) : null,
          ...details.genres.slice(0, 3).map(t.genre),
        ]}
      />
      {details.plot && <p>{details.plot}</p>}
      <People details={details} platforms={platforms} />
      {similar.length > 0 && (
        <Row title={t.similar}>
          {similar.map((x) => (
            <li key={x.id}>
              <Card title={x} />
            </li>
          ))}
        </Row>
      )}
    </div>
  )
}
