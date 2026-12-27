import { ArrowLeft, ChevronLeft, ChevronRight, CloudOff, Eye, EyeOff } from 'lucide-react'
import { useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { Link, useNavigate } from 'react-router'
import { expectTitle, type NewProfile, type Platform, type Title } from './api'
import { useMe, useSpeech } from './me'

/** Large pictures come from a service that offers several sizes. */
export function sized(
  url: string | null | undefined,
  size: 'w300' | 'w342' | 'w500' | 'w780' | 'w1280',
): string | undefined {
  return url
    ?.replace(/^http:\/\/image\.tmdb/, 'https://image.tmdb')
    .replace(/(image\.tmdb\.org\/t\/p\/)[^/]+/, `$1${size}`)
}

export function Picture({
  src,
  name,
  className = '',
  style,
  eager,
}: {
  src?: string
  name?: string
  className?: string
  style?: CSSProperties
  eager?: boolean
}) {
  const [state, setState] = useState<'waiting' | 'there' | 'missing'>(src ? 'waiting' : 'missing')
  const image = useRef<HTMLImageElement>(null)
  useEffect(() => {
    setState(!src ? 'missing' : image.current?.complete && image.current.naturalWidth ? 'there' : 'waiting')
  }, [src])
  return (
    <div className={`picture ${className}`} style={style}>
      {state === 'missing' ? (
        <span className="instead">{name || <Mark />}</span>
      ) : (
        <>
          <img
            ref={image}
            src={src}
            alt=""
            loading={eager ? 'eager' : 'lazy'}
            decoding="async"
            className={state}
            onLoad={() => setState('there')}
            onError={() => setState('missing')}
          />
        </>
      )}
    </div>
  )
}

export function Mark() {
  return (
    <svg viewBox="0 0 28 17" aria-hidden="true" className="mark-sofa">
      <path d="M7 0h14a3 3 0 0 1 3 3v2.200a4 4 0 0 0-3 3.800v1H7V9a4 4 0 0 0-3-3.800V3a3 3 0 0 1 3-3Z" />
      <path d="M2.700 7a2.200 2.200 0 0 1 2.200 2.200V12h18.200V9.200a2.200 2.200 0 1 1 4.400 0V14a2.500 2.500 0 0 1-2.500 2.500H3A2.500 2.500 0 0 1 .5 14V9.200A2.200 2.200 0 0 1 2.700 7Z" />
    </svg>
  )
}

export const titlePath = (id: string) => `/title/${encodeURIComponent(id)}`
export const channelPath = (id: string) => `/channel/${encodeURIComponent(id)}`

export const QUALITY = { uhd: '4K', fhd: 'Full HD', hd: 'HD', sd: 'Standard' }

export function playPath(
  id: string,
  episode?: { season: number; number: number },
  more: { version?: number; at?: number } = {},
) {
  const query = new URLSearchParams()
  if (episode && episode.number > 0) {
    query.set('season', String(episode.season))
    query.set('number', String(episode.number))
  }
  if (more.version) query.set('version', String(more.version))
  if (more.at !== undefined) query.set('at', String(more.at))
  return `/play/${encodeURIComponent(id)}${query.size ? `?${query}` : ''}`
}

/** The poster in `from` travels to the page that opens. Only this one: the same
    title can be there twice, and one page can lead to another of its kind. */
export function travel(from: Element) {
  for (const poster of document.querySelectorAll<HTMLElement>('.poster')) poster.style.viewTransitionName = ''
  const poster = from.querySelector<HTMLElement>('.poster')
  if (poster) poster.style.viewTransitionName = 'poster'
}

/** A film or series. */
export function Card({ title }: { title: Title }) {
  const { profile } = useMe()
  const to = titlePath(title.id)
  return (
    <Link
      to={to}
      viewTransition
      className="card"
      onPointerDown={() => expectTitle(profile.id, title.id)}
      onClick={(e) => travel(e.currentTarget)}
    >
      <Picture src={sized(title.image, 'w342')} className="poster" />
      <span className="card-name" title={title.name}>
        {title.name}
      </span>
      {title.year && <span className="card-more">{title.year}</span>}
    </Link>
  )
}

/** The picture of a channel, through our server. */
export const logoOf = (id: string, profile: number, image?: string | null) =>
  image ? `/api/picture?${new URLSearchParams({ profile: String(profile), id })}` : undefined

export function Logo({
  id,
  name,
  profile,
  image,
}: {
  id: string
  name: string
  profile: number
  image?: string | null
}) {
  return <Picture src={logoOf(id, profile, image)} name={name} className="logo" />
}

export const platformPath = (id: number) => `/platform/${id}`

/** The square picture that people know a platform by. */
export function PlatformLogo({ platform, eager }: { platform: Platform; eager?: boolean }) {
  return <Picture src={platform.logo ?? undefined} name={platform.name} className="platform-logo" eager={eager} />
}

/** A line of cards that scrolls sideways, with buttons for those who do not
    know that it does. */
export function Row({
  title,
  to,
  action,
  children,
  className = '',
}: {
  title: string
  to?: string
  action?: ReactNode
  children: ReactNode
  className?: string
}) {
  const t = useSpeech()
  const list = useRef<HTMLUListElement>(null)
  const [ends, setEnds] = useState({ start: true, end: true })
  useEffect(() => {
    const ul = list.current!
    const look = () => setEnds({ start: ul.scrollLeft < 8, end: ul.scrollLeft + ul.clientWidth > ul.scrollWidth - 8 })
    look()
    const size = new ResizeObserver(look)
    size.observe(ul)
    ul.addEventListener('scroll', look, { passive: true })
    return () => {
      size.disconnect()
      ul.removeEventListener('scroll', look)
    }
  }, [children])
  const move = (way: number) =>
    list.current?.scrollBy({ left: way * list.current.clientWidth * 0.85, behavior: 'smooth' })
  const heading = useId()
  return (
    <section className={`row ${className}`} aria-labelledby={heading}>
      <div className="row-top">
        <h2 id={heading}>{title}</h2>
        {to && (
          <Link to={to} className="see-all">
            {t.seeAll}
          </Link>
        )}
        {action}
      </div>
      <div className="row-frame">
        <ul ref={list} className="row-list">
          {children}
        </ul>
        <button
          className="row-move back"
          hidden={ends.start}
          onClick={() => move(-1)}
          aria-label={t.previous}
          tabIndex={-1}
        >
          <ChevronLeft />
        </button>
        <button className="row-move on" hidden={ends.end} onClick={() => move(1)} aria-label={t.next} tabIndex={-1}>
          <ChevronRight />
        </button>
      </div>
    </section>
  )
}

export function Choices<T extends string>({
  of,
  value,
  choose,
  label,
  className = 'choices',
}: {
  of: { id: T; text: string }[]
  value: T
  choose: (id: T) => void
  label: string
  className?: string
}) {
  const chosen = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    const button = chosen.current
    const list = button?.parentElement
    if (button && list) list.scrollLeft = button.offsetLeft - (list.clientWidth - button.offsetWidth) / 2
  }, [])
  return (
    <div className={className} role="group" aria-label={label}>
      {of.map((c) => (
        <button
          key={c.id}
          ref={c.id === value ? chosen : undefined}
          className="choice"
          aria-pressed={c.id === value}
          onClick={() => choose(c.id)}
        >
          {c.text}
        </button>
      ))}
    </div>
  )
}

/** A password that can be read while typing it: mistakes are hard to see
    otherwise. */
export function PasswordField({
  label,
  hint,
  value,
  change,
  fresh,
  focus,
}: {
  label: string
  hint?: string
  value: string
  change: (v: string) => void
  fresh?: boolean
  focus?: boolean
}) {
  const t = useSpeech()
  const id = useId()
  const [shown, setShown] = useState(false)
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <div className="secret">
        <input
          id={id}
          className="input"
          required
          minLength={fresh ? 8 : undefined}
          type={shown ? 'text' : 'password'}
          autoComplete={fresh ? 'new-password' : 'current-password'}
          autoCapitalize="none"
          spellCheck={false}
          data-first={focus}
          value={value}
          onChange={(e) => change(e.target.value)}
        />
        <button
          type="button"
          onClick={() => setShown(!shown)}
          aria-label={shown ? t.hidePassword : t.showPassword}
          title={shown ? t.hidePassword : t.showPassword}
        >
          {shown ? <EyeOff /> : <Eye />}
        </button>
      </div>
      {hint && <span className="hint">{hint}</span>}
    </div>
  )
}

/** What a person chooses among. It lights their pages. */
export const PALETTE = [
  'oklch(0.7 0.18 27)',
  'oklch(0.77 0.16 58)',
  'oklch(0.77 0.17 152)',
  'oklch(0.77 0.125 205)',
  'oklch(0.69 0.16 262)',
  'oklch(0.71 0.18 340)',
]
export const colourOf = (profile: { colour: number }) => PALETTE[profile.colour % PALETTE.length]!

export function Avatar({ profile, large }: { profile: Pick<NewProfile, 'name' | 'colour'>; large?: boolean }) {
  return (
    <span className="avatar" data-large={large} style={{ '--colour': colourOf(profile) }} aria-hidden="true">
      {[...profile.name.trim()][0]?.toLocaleUpperCase() ?? ''}
    </span>
  )
}

/** One icon becomes another. `of` names the one that is shown. */
export function Swap({ of, children }: { of: string; children: ReactNode }) {
  return (
    <span className="swap-icon">
      <span key={of}>{children}</span>
    </span>
  )
}

/** To where one comes from, or to `to` when the page was opened directly. */
export function Back({ to }: { to: string }) {
  const t = useSpeech()
  const go = useNavigate()
  return (
    <button className="button clear way-back" onClick={() => (history.state?.idx > 0 ? go(-1) : go(to))}>
      <ArrowLeft />
      {t.back}
    </button>
  )
}

export function Message({ icon, title, children }: { icon: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="message" role="status">
      {icon}
      <h2>{title}</h2>
      {children}
    </div>
  )
}

export function Failed({ retry, title }: { retry: () => void; title?: string }) {
  const t = useSpeech()
  return (
    <Message icon={<CloudOff />} title={title ?? t.wrong}>
      <p className="quiet">{t.wrongHint}</p>
      <button className="button main" onClick={retry}>
        {t.retry}
      </button>
    </Message>
  )
}

export function NotFound() {
  const t = useSpeech()
  return (
    <div className="page">
      <Message icon={<CloudOff />} title={t.notFound}>
        <Link to="/" className="button main">
          {t.toHome}
        </Link>
      </Message>
    </div>
  )
}

/** Outside of everything, so without the chosen language. */
export function Oops() {
  return (
    <div className="message">
      <h2>Canapp</h2>
      <button className="button main" onClick={() => location.assign('/')}>
        Recharger / Reload
      </button>
    </div>
  )
}

export function PosterRowSkeleton() {
  return (
    <section className="row" aria-hidden="true">
      <div className="row-top">
        <div className="skeleton" style={{ width: '12rem', height: '1.75rem' }} />
      </div>
      <ul className="row-list">
        {Array.from({ length: 9 }, (_, i) => (
          <li key={i}>
            <div className="skeleton poster" />
          </li>
        ))}
      </ul>
    </section>
  )
}
