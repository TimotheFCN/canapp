import { useQuery } from '@tanstack/react-query'
import { lazy, Suspense, useState } from 'react'
import { Link } from 'react-router'
import { orderPlatforms, queries } from './api'
import { useMe, useSpeech } from './me'
import { PlatformLogo, platformPath, Row } from './parts'

/** What moves them only comes when someone does. */
const Movable = lazy(async () => ({ default: (await import('./arrange')).Movable }))

/** The streaming platforms, in the order this person gives them. */
export function Platforms() {
  const t = useSpeech()
  const { profile } = useMe()
  const { data: platforms = [] } = useQuery(queries.platforms(profile.id))
  const [arranging, setArranging] = useState(false)
  if (platforms.length === 0) return null
  const button = platforms.length > 1 && (
    <button className="see-all" onClick={() => setArranging(!arranging)}>
      {arranging ? t.done : t.reorder}
    </button>
  )
  return (
    <Row title={t.platforms} action={button} className={arranging ? 'platforms arranging' : 'platforms'}>
      {arranging ? (
        <Suspense>
          <Movable platforms={platforms} save={(order) => void orderPlatforms(profile.id, order)} />
        </Suspense>
      ) : (
        platforms.map((p) => (
          <li key={p.id}>
            <Link to={platformPath(p.id)} className="card" aria-label={p.name} title={p.name}>
              <PlatformLogo platform={p} />
            </Link>
          </li>
        ))
      )}
    </Row>
  )
}
