import { Clapperboard, House, Library, Search, Tv } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import { Link, NavLink, Outlet, ScrollRestoration, useLocation } from 'react-router'
import { Avatar } from '../components/avatar'
import { BrandMark } from '../components/brand-mark'
import { useI18n } from '../i18n'
import { leanToPointer } from '../lib/poster-tilt'
import { useSession } from './session'

type To = '/' | '/live' | '/films' | '/series' | '/search'

/** Where a page belongs: a film is among the films, wherever one comes from. */
function placeOf(path: string): To | undefined {
  const [, page, id = ''] = decodeURIComponent(path).split('/')
  switch (page) {
    case '':
    case 'platform':
      return '/'
    case 'live':
    case 'channel':
      return '/live'
    case 'films':
      return '/films'
    case 'series':
      return '/series'
    case 'search':
      return '/search'
    case 'title':
      return id.startsWith('series:') ? '/series' : '/films'
  }
}

const PLACES = [
  { to: '/', text: 'home', Icon: House },
  { to: '/live', text: 'live', Icon: Tv },
  { to: '/films', text: 'films', Icon: Clapperboard },
  { to: '/series', text: 'series', Icon: Library },
] as const

/** The bar at the top, the page, and the places at the bottom of a phone. */
export function Shell() {
  const t = useI18n()
  const { profile } = useSession()
  // Nothing says which channels are for children.
  const places = PLACES.filter((p) => !profile.child || p.to !== '/live')
  const here = placeOf(useLocation().pathname)
  const [scrolled, setScrolled] = useState(false)
  useEffect(() => {
    const look = () => setScrolled(window.scrollY > 12)
    look()
    window.addEventListener('scroll', look, { passive: true })
    return () => window.removeEventListener('scroll', look)
  }, [])

  useEffect(leanToPointer, [])

  return (
    <>
      <header className="top" data-scrolled={scrolled}>
        <Link to="/" className="brand" aria-label="Canapp">
          <BrandMark />
          <span>Canapp</span>
        </Link>
        <nav className="places" aria-label="Canapp">
          {places.map(({ to, text }) => (
            <Place key={to} to={to} here={here}>
              {t[text]}
            </Place>
          ))}
        </nav>
        <div className="top-end">
          <Place to="/search" here={here} className="top-search">
            <Search aria-hidden="true" />
            {t.search}
          </Place>
          <NavLink to="/settings" className="top-me" aria-label={`${profile.name}, ${t.settings}`} title={t.settings}>
            <Avatar profile={profile} />
          </NavLink>
        </div>
      </header>
      <main>
        <Outlet />
      </main>
      <nav className="tabs" aria-label="Canapp">
        {[...places, { to: '/search', text: 'search', Icon: Search } as const].map(({ to, text, Icon }) => (
          <Place key={to} to={to} here={here}>
            <Icon aria-hidden="true" />
            <span>{t[text]}</span>
          </Place>
        ))}
      </nav>
      {/* A page opened directly has no key of its own. */}
      <ScrollRestoration getKey={(place) => (place.key === 'default' ? place.pathname : place.key)} />
    </>
  )
}

/** `className`: of a place that stands apart. */
function Place({
  to,
  here,
  className = '',
  children,
}: {
  to: To
  here: To | undefined
  className?: string
  children: ReactNode
}) {
  const active = to === here
  return (
    <Link to={to} className={active ? `${className} active` : className} aria-current={active ? 'page' : undefined}>
      {children}
    </Link>
  )
}
