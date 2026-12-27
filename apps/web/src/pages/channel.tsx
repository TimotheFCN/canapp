import { useQuery } from '@tanstack/react-query'
import { Play, Star } from 'lucide-react'
import { Link, useParams } from 'react-router'
import { queries, setFavourite } from '../api'
import { useSession } from '../app/session'
import { useAmbientLight } from '../components/ambient-background'
import { BackButton } from '../components/back-button'
import { Failed } from '../components/message'
import { ChannelLogo } from '../components/picture'
import { Swap } from '../components/swap'
import { Guide } from '../features/guide/guide'
import { useI18n } from '../i18n'
import { logoOf } from '../lib/images'
import { playPath } from '../lib/paths'
import { NotFound } from './not-found'

export function ChannelPage() {
  const { id = '' } = useParams()
  return <OneChannel key={id} id={id} />
}

function OneChannel({ id }: { id: string }) {
  const t = useI18n()
  const { profile } = useSession()
  const page = useQuery(queries.title(profile.id, id))
  useAmbientLight(logoOf(id, profile.id, page.data?.title.image))

  if (page.isError)
    return page.error.message === '404' ? (
      <NotFound />
    ) : (
      <div className="page">
        <Failed retry={() => void page.refetch()} />
      </div>
    )
  const title = page.data?.title
  const favourite = page.data?.favourite ?? false

  return (
    <div className="page">
      <BackButton to="/live" />
      <div className="channel-top">
        {title && <ChannelLogo id={id} name={title.name} profile={profile.id} image={title.image} />}
        <h1>{title?.name}</h1>
        <div className="channel-actions">
          <Link to={playPath(id)} className="button main">
            <Play fill="currentColor" />
            {t.watchLive}
          </Link>
          <button
            className="button clear round star"
            aria-pressed={favourite}
            onClick={() => void setFavourite(profile.id, id, !favourite)}
            aria-label={favourite ? t.removeFavourite : t.addFavourite}
            title={favourite ? t.removeFavourite : t.addFavourite}
          >
            <Swap of={String(favourite)}>
              <Star fill={favourite ? 'currentColor' : 'none'} />
            </Swap>
          </button>
        </div>
      </div>
      <Guide id={id} channel={title} />
    </div>
  )
}
