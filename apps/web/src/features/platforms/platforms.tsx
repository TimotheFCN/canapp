import { useQuery } from '@tanstack/react-query'
import { lazy, Suspense, useState } from 'react'
import { Link } from 'react-router'
import { orderPlatforms, queries } from '../../api'
import { useSession } from '../../app/session'
import { PlatformLogo } from '../../components/picture'
import { Row } from '../../components/row'
import { useI18n } from '../../i18n'
import { platformPath } from '../../lib/paths'

/** What moves them only comes when someone does. */
const MovablePlatforms = lazy(async () => ({ default: (await import('./movable-platforms')).MovablePlatforms }))

/** The streaming platforms, in the order this person gives them. */
export function Platforms() {
  const t = useI18n()
  const { profile } = useSession()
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
          <MovablePlatforms platforms={platforms} save={(order) => void orderPlatforms(profile.id, order)} />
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
