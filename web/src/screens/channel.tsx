import { useQuery } from '@tanstack/react-query'
import { ArrowLeft, CirclePlay, Play, Star, Tv } from 'lucide-react'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router'
import { queries, setFavourite, type Programme } from '../api'
import { present } from '../clock'
import { useMe, useSpeech } from '../me'
import { Choices, Failed, Logo, Message, NotFound, playPath } from '../parts'
import { dayOf, fromStart, OnAir, ProgrammeSheet, stateOf } from '../programme'

export function ChannelPage() {
  const { id = '' } = useParams()
  return <OneChannel key={id} id={id} />
}

/** What a channel showed and will show, by day. */
function OneChannel({ id }: { id: string }) {
  const t = useSpeech()
  const go = useNavigate()
  const { profile } = useMe()
  const page = useQuery(queries.title(profile.id, id))
  const schedule = useQuery(queries.schedule(profile.id, id))
  const [now, setNow] = useState(present)
  useEffect(() => {
    const every = setInterval(() => setNow(present()), 30_000)
    return () => clearInterval(every)
  }, [])
  const [chosen, setChosen] = useState<string>()
  const [open, setOpen] = useState<Programme>()
  const days = useMemo(() => [...Map.groupBy(schedule.data?.programmes ?? [], (p) => dayOf(p.start))].sort(([a], [b]) => a - b), [schedule.data])

  if (page.isError) return page.error.message === '404' ? <NotFound /> : <div className="page"><Failed retry={() => void page.refetch()} /></div>
  const title = page.data?.title
  const favourite = page.data?.favourite ?? false
  const today = String(dayOf(now))
  const day = chosen ?? (days.some(([d]) => String(d) === today) ? today : String(days[0]?.[0]))
  const shown = days.find(([d]) => String(d) === day)?.[1] ?? []

  return (
    <div className="page">
      <button className="button clear" onClick={() => (history.state?.idx > 0 ? go(-1) : go('/live', { viewTransition: true }))}><ArrowLeft />{t.back}</button>
      <div className="channel-top">
        {title && <Logo id={id} name={title.name} profile={profile.id} image={title.image} />}
        <h1>{title?.name}</h1>
        <div className="channel-actions">
          <Link to={playPath(id)} className="button main"><Play fill="currentColor" />{t.watchLive}</Link>
          <button className="button clear round star" aria-pressed={favourite} onClick={() => void setFavourite(profile.id, id, !favourite)} aria-label={favourite ? t.removeFavourite : t.addFavourite} title={favourite ? t.removeFavourite : t.addFavourite}><Star fill={favourite ? 'currentColor' : 'none'} /></button>
        </div>
      </div>
      {schedule.isError ? (
        <Failed retry={() => void schedule.refetch()} />
      ) : !schedule.data ? (
        <div className="programmes" aria-hidden="true">{Array.from({ length: 7 }, (_, i) => <div key={i} className="skeleton programme" />)}</div>
      ) : days.length === 0 ? (
        <Message icon={<Tv />} title={t.noGuide} />
      ) : (
        <>
          <div className="days"><Choices of={days.map(([d]) => ({ id: String(d), text: t.day(d) }))} value={day} choose={setChosen} label={t.programmes} /></div>
          <ol className="programmes" key={day}>
            {shown.map((p) => <OneProgramme key={p.start} id={id} programme={p} now={now} replayDays={schedule.data.replay_days} open={setOpen} />)}
          </ol>
        </>
      )}
      {open && title && <ProgrammeSheet channel={title} replayDays={schedule.data?.replay_days ?? 0} programme={open} close={() => setOpen(undefined)} />}
    </div>
  )
}

function OneProgramme({ id, programme: p, now, replayDays, open }: { id: string; programme: Programme; now: number; replayDays: number; open: (p: Programme) => void }) {
  const t = useSpeech()
  const { when, kept } = stateOf(p, replayDays, now)
  const on = when === 'on'
  // What is on now is what people look for first, often far down the day.
  const show = useCallback((li: HTMLLIElement | null) => { if (on && li && li.getBoundingClientRect().bottom > innerHeight) li.scrollIntoView({ block: 'center' }) }, []) // eslint-disable-line -- only when the list appears
  const text = (
    <>
      <span className="numbers programme-time">{t.time(p.start)}</span>
      <span className="programme-text">
        <span className="programme-name">{p.title}</span>
        {p.subtitle && <span className="quiet">{p.subtitle}</span>}
        {p.description && <span className="programme-plot">{p.description}</span>}
        {on && <OnAir now={p} />}
      </span>
    </>
  )
  return (
    <li ref={show} className="programme" data-on={on}>
      {on ? <Link to={playPath(id)} className="programme-link">{text}</Link>
        : kept ? <Link to={fromStart(id, p)} className="programme-link">{text}<CirclePlay className="programme-play" aria-hidden="true" /></Link>
          : <button className="programme-link quiet" onClick={() => open(p)}>{text}</button>}
      {on && kept && <Link to={fromStart(id, p)} className="button">{t.fromStart}</Link>}
    </li>
  )
}
