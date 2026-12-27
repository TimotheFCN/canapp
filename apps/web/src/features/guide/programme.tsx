import { ChevronRight, Play } from 'lucide-react'
import { Link } from 'react-router'
import type { Programme, Title } from '../../api'
import { useSession } from '../../app/session'
import { ChannelLogo } from '../../components/picture'
import { Sheet } from '../../components/sheet'
import { useI18n } from '../../i18n'
import { present } from '../../lib/clock'
import { channelPath, playPath } from '../../lib/paths'

const DAY = 86_400

/** Midnight here, in Unix seconds. */
export const dayOf = (time: number) => new Date(time * 1000).setHours(0, 0, 0, 0) / 1000

/** When the evening starts. Until 5 in the morning, it is still the last one. */
export const eveningOf = (time: number) => new Date((time - 5 * 3600) * 1000).setHours(20, 45, 0, 0) / 1000

/** How far a programme is, and whether its channel kept its beginning. */
export function stateOf(p: Programme, replayDays: number, now: number) {
  const when = p.start > now ? 'coming' : now < p.stop ? 'on' : 'over'
  return { when, kept: when !== 'coming' && p.start > now - replayDays * DAY } as const
}

export const fromStart = (channel: string, p: Programme) => playPath(channel, undefined, { at: p.start + 1 })

export function OnAir({ now }: { now: Programme }) {
  const share = (present() - now.start) / (now.stop - now.start)
  return (
    <span className="bar">
      <span style={{ width: `${Math.min(100, Math.max(0, share * 100))}%` }} />
    </span>
  )
}

/** One programme, and what can be done with it now. */
export function ProgrammeSheet({
  channel,
  replayDays,
  programme: p,
  close,
}: {
  channel: Title
  replayDays: number
  programme: Programme
  close: () => void
}) {
  const t = useI18n()
  const { profile } = useSession()
  const { when, kept } = stateOf(p, replayDays, present())
  return (
    <Sheet title={p.title} close={close}>
      <Link to={channelPath(channel.id)} className="sheet-channel">
        <ChannelLogo id={channel.id} name={channel.name} profile={profile.id} image={channel.image} />
        <span>
          {channel.name}
          <span className="quiet">
            {t.day(dayOf(p.start))}, {t.time(p.start)} – {t.time(p.stop)}
          </span>
        </span>
        <ChevronRight aria-hidden="true" />
      </Link>
      {when === 'on' && <OnAir now={p} />}
      {p.subtitle && <p>{p.subtitle}</p>}
      {p.description && <p className="quiet">{p.description}</p>}
      {(when === 'on' || kept) && (
        <div className="sheet-end">
          {when === 'on' && (
            <Link to={playPath(channel.id)} className="button main" data-first>
              <Play fill="currentColor" />
              {t.watchLive}
            </Link>
          )}
          {when === 'on' && kept && (
            <Link to={fromStart(channel.id, p)} className="button">
              {t.fromStart}
            </Link>
          )}
          {when === 'over' && kept && (
            <Link to={fromStart(channel.id, p)} className="button main" data-first>
              <Play fill="currentColor" />
              {t.watch}
            </Link>
          )}
        </div>
      )}
    </Sheet>
  )
}
