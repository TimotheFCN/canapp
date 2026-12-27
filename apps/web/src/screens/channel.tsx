import { useQuery } from '@tanstack/react-query'
import { Play, Star } from 'lucide-react'
import { Link, useParams } from 'react-router'
import { queries, setFavourite } from '../api'
import { Guide } from '../guide'
import { useMe, useSpeech } from '../me'
import { Back, Failed, Logo, logoOf, NotFound, playPath, Swap } from '../parts'
import { useLight } from '../room'

export function ChannelPage() {
  const { id = '' } = useParams()
  return <OneChannel key={id} id={id} />
}

function OneChannel({ id }: { id: string }) {
  const t = useSpeech()
  const { profile } = useMe()
  const page = useQuery(queries.title(profile.id, id))
  useLight(logoOf(id, profile.id, page.data?.title.image))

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
      <Back to="/live" />
      <div className="channel-top">
        {title && <Logo id={id} name={title.name} profile={profile.id} image={title.image} />}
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
