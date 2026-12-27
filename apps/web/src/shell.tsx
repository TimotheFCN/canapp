import { useQuery } from '@tanstack/react-query'
import { Clapperboard, House, Library, Search, Tv } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import { Link, NavLink, Outlet, ScrollRestoration, useLocation } from 'react-router'
import { api, client, queries, type Account, type Profile } from './api'
import { deviceLanguage, isLanguage, speak } from './i18n'
import { MeContext, SpeechContext, useMe, useSpeech } from './me'
import { leanToPointer } from './lean'
import { Avatar, colourOf, Failed, Mark } from './parts'
import { Room } from './room'
import { PasswordAgain, Setup, SignIn } from './screens/door'
import { Welcome, Who } from './screens/profiles'

const REMEMBERED = 'canapp.profile'
/** Of the lamp, while nobody is there. */
const LAMP = 'oklch(0.75 0.15 75)'

/** Finds out who is there before showing anything else. */
export function Doors() {
  const door = useQuery(queries.door())
  const speech = speak(deviceLanguage())
  if (door.data?.account) return <Inside account={door.data.account} key={door.data.account.id} />
  return (
    <SpeechContext value={speech}>
      <Spoken />
      <Room colour={LAMP}>
        {door.isError ? (
          <Failed retry={() => void door.refetch()} />
        ) : !door.data ? null : door.data.state === 'new' ? (
          <Setup />
        ) : (
          <SignIn />
        )}
      </Room>
    </SpeechContext>
  )
}

/** Tells the browser which language it shows. */
function Spoken() {
  const { language } = useSpeech()
  useEffect(() => {
    document.documentElement.lang = language
  }, [language])
  return null
}

function Inside({ account }: { account: Account }) {
  const profiles = useQuery(queries.profiles())
  const [id, setId] = useState(() => Number(localStorage.getItem(REMEMBERED)) || null)
  // Someone alone is not asked who they are.
  const only = profiles.data?.length === 1 ? profiles.data[0] : undefined
  const [asked, setAsked] = useState(false)
  const chosen = profiles.data?.find((p) => p.id === id) ?? (asked ? undefined : only)
  const profile = chosen?.locked ? undefined : chosen
  const language = profile?.language ?? deviceLanguage()
  const speech = speak(isLanguage(language) ? language : 'en')

  const choose = (p: Profile | null) => {
    if (p) localStorage.setItem(REMEMBERED, String(p.id))
    else localStorage.removeItem(REMEMBERED)
    setAsked(!p)
    setId(p?.id ?? null)
  }
  const leave = async () => {
    // Before anyone can choose again, or a PIN would not be asked.
    if (profile?.pin) {
      await api.POST('/api/profiles/close').catch(() => {})
      await client.invalidateQueries({ queryKey: ['profiles'] })
    }
    choose(null)
  }

  return (
    <SpeechContext value={speech}>
      <Spoken />
      <Room colour={profile ? colourOf(profile) : LAMP}>
        {profiles.isError ? (
          <Failed retry={() => void profiles.refetch()} />
        ) : !profiles.data ? null : profiles.data.length === 0 ? (
          <Welcome account={account} done={choose} />
        ) : !profile ? (
          <Who account={account} profiles={profiles.data} choose={choose} />
        ) : (
          <MeContext value={{ account, profile, leave: () => void leave() }}>
            <Outlet />
          </MeContext>
        )}
        <PasswordAgain account={account} />
      </Room>
    </SpeechContext>
  )
}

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

export function Shell() {
  const t = useSpeech()
  const { profile } = useMe()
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
          <Mark />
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
