import { Link } from 'react-router'
import { OnAir } from './programme'
import type { Channel } from '../../api'
import { useSession } from '../../app/session'
import { ChannelLogo } from '../../components/picture'
import { useI18n } from '../../i18n'
import { playPath } from '../../lib/paths'

/** A channel and what is on. */
export function ChannelLink({ channel: { title, now, next }, replace }: { channel: Channel; replace?: boolean }) {
  const t = useI18n()
  const { profile } = useSession()
  return (
    <Link to={playPath(title.id)} replace={replace} className="channel-link">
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
  )
}
