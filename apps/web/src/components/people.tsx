import { Link } from 'react-router'
import { PlatformLogo } from './picture'
import type { Platform, Schemas } from '../api'
import { useI18n } from '../i18n'
import { platformPath } from '../lib/paths'

/** Who made a title, and where it is offered. */
export function People({ details, platforms = [] }: { details: Schemas['Details']; platforms?: Platform[] }) {
  const t = useI18n()
  if (!details.director && details.cast.length === 0 && platforms.length === 0) return null
  return (
    <dl className="people">
      {details.director && (
        <>
          <dt>{t.directedBy}</dt>
          <dd>
            <Person name={details.director} />
          </dd>
        </>
      )}
      {details.cast.length > 0 && (
        <>
          <dt>{t.cast}</dt>
          <dd>
            {details.cast.slice(0, 6).map((name) => (
              <Person key={name} name={name} />
            ))}
          </dd>
        </>
      )}
      {platforms.length > 0 && (
        <>
          <dt>{platforms.length > 1 ? t.platforms : t.platform}</dt>
          <dd>
            {platforms.map((p) => (
              <Link key={p.id} to={platformPath(p.id)} className="person with-logo">
                <PlatformLogo platform={p} eager />
                {p.name}
              </Link>
            ))}
          </dd>
        </>
      )}
    </dl>
  )
}

/** Leads to what else this person made. */
function Person({ name }: { name: string }) {
  return (
    <Link to={`/search?${new URLSearchParams({ q: name })}`} className="person">
      {name}
    </Link>
  )
}
