import { useQuery } from '@tanstack/react-query'
import { Play, Tv } from 'lucide-react'
import { memo, useCallback, useEffect, useMemo, useState, type ReactNode } from 'react'
import { Link } from 'react-router'
import { type Programme, queries, type Title } from '../../api'
import { useSession } from '../../app/session'
import { Choices } from '../../components/choices'
import { Failed, Message } from '../../components/message'
import { useI18n } from '../../i18n'
import { centre } from '../../lib/centre'
import { present } from '../../lib/clock'
import { playPath } from '../../lib/paths'
import { dayOf, fromStart, OnAir, ProgrammeSheet, stateOf } from './programme'

/** Inside the player: what plays, and how to play something else there. */
export interface Inside {
  /** A moment of the programme that is watched. */
  at: number
  /** Without a programme: live. */
  play: (programme?: Programme) => void
  /** What can be there instead of the programmes. */
  instead?: { name: string; shown: boolean; show: (shown: boolean) => void; list: ReactNode }
}

/** What a channel showed and will show, by day. It opens where the picture is,
    or on what is on now. */
export const Guide = memo(function Guide({ id, channel, inside }: { id: string; channel?: Title; inside?: Inside }) {
  const t = useI18n()
  const { profile } = useSession()
  const schedule = useQuery(queries.schedule(profile.id, id))
  const [now, setNow] = useState(present)
  useEffect(() => {
    const every = setInterval(() => setNow(present()), 30_000)
    return () => clearInterval(every)
  }, [])
  const [chosen, setChosen] = useState<string>()
  const [open, setOpen] = useState<Programme>()
  const days = useMemo(
    () => [...Map.groupBy(schedule.data?.programmes ?? [], (p) => dayOf(p.start))].sort(([a], [b]) => a - b),
    [schedule.data],
  )

  const at = inside?.at ?? now
  // After midnight, it can still be a programme of the evening before. When two
  // overlap, the player names the last one.
  const current = schedule.data?.programmes.findLast((p) => p.start <= at && at < p.stop)
  const here = String(dayOf(current?.start ?? at))
  const day = chosen ?? (days.some(([d]) => String(d) === here) ? here : String(days[0]?.[0]))
  const { instead } = inside ?? {}
  const list = () => {
    if (instead?.shown) return instead.list
    if (schedule.isError) return <Failed retry={() => void schedule.refetch()} />
    if (!schedule.data)
      return (
        <div className="programmes" aria-hidden="true">
          {Array.from({ length: 7 }, (_, i) => (
            <div key={i} className="skeleton programme" />
          ))}
        </div>
      )
    if (days.length === 0) return <Message icon={<Tv />} title={t.noGuide} />
    return (
      <ol className="programmes player-list" key={day}>
        {days
          .find(([d]) => String(d) === day)?.[1]
          .map((p) => (
            <OneProgramme
              key={p.start}
              id={id}
              programme={p}
              current={p === current}
              now={now}
              replayDays={schedule.data.replay_days}
              play={inside?.play}
              open={setOpen}
            />
          ))}
      </ol>
    )
  }
  return (
    <>
      {(instead || days.length > 0) && (
        <div className="days">
          {instead && (
            <button className="choice" aria-pressed={instead.shown} onClick={() => instead.show(!instead.shown)}>
              {instead.name}
            </button>
          )}
          {days.length > 0 && (
            <Choices
              of={days.map(([d]) => ({ id: String(d), text: t.day(d) }))}
              value={day}
              off={instead?.shown}
              choose={(d) => {
                setChosen(d)
                instead?.show(false)
              }}
              label={t.guide}
            />
          )}
        </div>
      )}
      {list()}
      {open && channel && schedule.data && (
        <ProgrammeSheet
          channel={channel}
          replayDays={schedule.data.replay_days}
          programme={open}
          close={() => setOpen(undefined)}
        />
      )}
    </>
  )
})

function OneProgramme({
  id,
  programme: p,
  current,
  now,
  replayDays,
  play,
  open,
}: {
  id: string
  programme: Programme
  current: boolean
  now: number
  replayDays: number
  play?: Inside['play']
  open: (p: Programme) => void
}) {
  const t = useI18n()
  const { when, kept } = stateOf(p, replayDays, now)
  const on = when === 'on'
  const show = useCallback((li: HTMLLIElement | null) => {
    if (current && li) centre(li)
  }, []) // oxlint-disable-line react-hooks/exhaustive-deps -- only when the list appears
  const text = (
    <>
      <span className="programme-time">{t.time(p.start)}</span>
      <span className="programme-text">
        <span className="programme-name">{p.title}</span>
        {p.subtitle && <span className="quiet">{p.subtitle}</span>}
        {p.description && <span className="programme-plot">{p.description}</span>}
        {on && <OnAir now={p} />}
        {on && play && <span className="is-live">{t.isLive}</span>}
      </span>
    </>
  )
  const icon = <Play className="programme-play" fill="currentColor" aria-hidden="true" />
  return (
    <li ref={show} className="programme" data-on={current} aria-current={current || undefined}>
      {play ? (
        on || kept ? (
          <button className="programme-link" onClick={() => play(on ? undefined : p)}>
            {text}
            {!on && !current && icon}
          </button>
        ) : (
          <div className="programme-link quiet">{text}</div>
        )
      ) : on ? (
        <Link to={playPath(id)} className="programme-link">
          {text}
        </Link>
      ) : kept ? (
        <Link to={fromStart(id, p)} className="programme-link">
          {text}
          {icon}
        </Link>
      ) : (
        <button className="programme-link quiet" onClick={() => open(p)}>
          {text}
        </button>
      )}
      {on &&
        kept &&
        (play ? (
          <button className="button" onClick={() => play(p)}>
            {t.fromStart}
          </button>
        ) : (
          <Link to={fromStart(id, p)} className="button">
            {t.fromStart}
          </Link>
        ))}
    </li>
  )
}
