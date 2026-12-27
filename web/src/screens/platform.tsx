import { useQuery } from '@tanstack/react-query'
import { ArrowLeft } from 'lucide-react'
import { useNavigate, useParams } from 'react-router'
import { queries, type Kinds, type Sort } from '../api'
import { useMe, useSpeech } from '../me'
import { Card, Failed, NotFound, PlatformLogo, PosterRowSkeleton, Row } from '../parts'

/** What one streaming platform offers, among what can be watched here. */
export function PlatformPage() {
  const t = useSpeech()
  const go = useNavigate()
  const { profile } = useMe()
  const id = Number(useParams().id)
  const platforms = useQuery(queries.platforms(profile.id))
  const platform = platforms.data?.find((p) => p.id === id)
  if (platforms.isError) return <div className="page"><Failed retry={() => void platforms.refetch()} /></div>
  if (platforms.data && !platform) return <NotFound />
  return (
    <div className="page">
      <button className="button clear" onClick={() => (history.state?.idx > 0 ? go(-1) : go('/', { viewTransition: true }))}><ArrowLeft />{t.back}</button>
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
  const { profile } = useMe()
  const titles = useQuery(queries.offered(profile.id, kind, platform, sort))
  if (titles.isPending) return <PosterRowSkeleton />
  if (!titles.data?.length) return null
  const to = `${kind === 'movie' ? '/films' : '/series'}?${new URLSearchParams({ platform: String(platform), sort })}`
  return <Row title={name} to={to}>{titles.data.map((x) => <li key={x.id}><Card title={x} /></li>)}</Row>
}
