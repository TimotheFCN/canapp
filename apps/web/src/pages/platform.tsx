import { useQuery } from '@tanstack/react-query'
import { useParams } from 'react-router'
import { type Kinds, queries, type Sort } from '../api'
import { useSession } from '../app/session'
import { useAmbientLight } from '../components/ambient-background'
import { BackButton } from '../components/back-button'
import { Card } from '../components/card'
import { Failed } from '../components/message'
import { PlatformLogo } from '../components/picture'
import { PosterRowSkeleton, Row } from '../components/row'
import { useI18n } from '../i18n'
import { NotFound } from './not-found'

/** What one streaming platform offers, among what can be watched here. */
export function PlatformPage() {
  const t = useI18n()
  const { profile } = useSession()
  const id = Number(useParams().id)
  const platforms = useQuery(queries.platforms(profile.id))
  const platform = platforms.data?.find((p) => p.id === id)
  useAmbientLight(platform?.logo)
  if (platforms.isError)
    return (
      <div className="page">
        <Failed retry={() => void platforms.refetch()} />
      </div>
    )
  if (platforms.data && !platform) return <NotFound />
  return (
    <div className="page">
      <BackButton to="/" />
      <div className="platform-top">
        {platform && <PlatformLogo platform={platform} eager />}
        <h1>{platform?.name}</h1>
      </div>
      <Offered name={t.popularFilms} kind="movie" platform={id} sort="popular" />
      <Offered name={t.popularSeries} kind="series" platform={id} sort="popular" />
      <Offered name={t.newFilms} kind="movie" platform={id} sort="recent" />
      <Offered name={t.newSeries} kind="series" platform={id} sort="recent" />
    </div>
  )
}

function Offered({ name, kind, platform, sort }: { name: string; kind: Kinds; platform: number; sort: Sort }) {
  const { profile } = useSession()
  const titles = useQuery(queries.offered(profile.id, kind, platform, sort))
  if (titles.isPending) return <PosterRowSkeleton />
  if (!titles.data?.length) return null
  const to = `${kind === 'movie' ? '/films' : '/series'}?${new URLSearchParams({ platform: String(platform), sort })}`
  return (
    <Row title={name} to={to}>
      {titles.data.map((x) => (
        <li key={x.id}>
          <Card title={x} />
        </li>
      ))}
    </Row>
  )
}
