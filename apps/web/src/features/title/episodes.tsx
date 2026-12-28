import { useQuery } from '@tanstack/react-query'
import { Play } from 'lucide-react'
import { useState } from 'react'
import { Link } from 'react-router'
import { type Episode, queries, type Watch } from '../../api'
import { useSession } from '../../app/session'
import { Choices } from '../../components/choices'
import { Failed } from '../../components/message'
import { Picture } from '../../components/picture'
import { useI18n } from '../../i18n'
import { centre } from '../../lib/centre'
import { sized } from '../../lib/images'
import { playPath } from '../../lib/paths'

export const finished = (w: Watch) => w.duration > 0 && w.position >= w.duration * 0.93

/** The episode someone should press "Watch" for. */
export function upNext(episodes: Episode[], watched: Watch[]): { episode: Episode; at: number } | undefined {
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

/** Those of a series, by season. `current`: inside the player, the one that is watched. */
export function Episodes({
  id,
  watched,
  current,
}: {
  id: string
  watched: Watch[]
  current?: Pick<Episode, 'season' | 'number'>
}) {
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
  const on = (e: Episode) => e.season === current?.season && e.number === current.number
  // Extras last.
  const seasons = [...new Set(all.map((e) => e.season))].sort((a, b) => (a || 1e6) - (b || 1e6))
  const season = chosen ?? current?.season ?? upNext(all, watched)?.episode.season ?? seasons[0]!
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
      <ol key={season} className={current && 'player-list'}>
        {all
          .filter((e) => e.season === season)
          .map((e) => {
            const watch = watched.find((w) => w.season === e.season && w.number === e.number)
            const text = (
              <>
                <span className="still">
                  <Picture src={sized(e.image, 'w500')} />
                  {!on(e) && (
                    <span className="still-play">
                      <Play fill="currentColor" aria-hidden="true" />
                    </span>
                  )}
                  {watch && (
                    <span className="bar">
                      <span style={{ width: `${finished(watch) ? 100 : (watch.position / watch.duration) * 100}%` }} />
                    </span>
                  )}
                </span>
                <span className="episode-text">
                  <span className="episode-name">{e.name ? `${e.number}. ${e.name}` : t.episode(e.number)}</span>
                  {!!e.minutes && <span className="quiet">{t.minutes(e.minutes)}</span>}
                  {e.plot && <span className="episode-plot">{e.plot}</span>}
                </span>
              </>
            )
            return on(e) ? (
              <li key={e.number} ref={show} aria-current="true">
                <div className="episode">{text}</div>
              </li>
            ) : (
              <li key={e.number}>
                <Link
                  to={playPath(id, e, watch && !finished(watch) ? { at: watch.position } : {})}
                  replace={!!current}
                  className="episode"
                >
                  {text}
                </Link>
              </li>
            )
          })}
      </ol>
    </section>
  )
}

const show = (li: HTMLLIElement | null) => {
  if (li) centre(li)
}
