import { ChevronLeft, ChevronRight, CloudOff, Eye, EyeOff, X } from 'lucide-react'
import { motion } from 'motion/react'
import { useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { Link, useViewTransitionState } from 'react-router'
import { expectTitle, type NewProfile, type Platform, type Title } from './api'
import { useMe, useSpeech } from './me'

/** Large pictures come from a service that offers several sizes. */
export function sized(url: string | null | undefined, size: 'w342' | 'w500' | 'w780' | 'w1280'): string | undefined {
  return url?.replace(/^http:\/\/image\.tmdb/, 'https://image.tmdb').replace(/(image\.tmdb\.org\/t\/p\/)[^/]+/, `$1${size}`)
}

export function Picture({ src, name, className = '', style, eager }: { src?: string; name?: string; className?: string; style?: CSSProperties; eager?: boolean }) {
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
        <img ref={image} src={src} alt="" loading={eager ? 'eager' : 'lazy'} decoding="async" className={state} onLoad={() => setState('there')} onError={() => setState('missing')} />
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

export function playPath(id: string, episode?: { season: number; number: number }, more: { version?: number; at?: number } = {}) {
  const query = new URLSearchParams()
  if (episode && episode.number > 0) {
    query.set('season', String(episode.season))
    query.set('number', String(episode.number))
  }
  if (more.version) query.set('version', String(more.version))
  if (more.at !== undefined) query.set('at', String(more.at))
  return `/play/${encodeURIComponent(id)}${query.size ? `?${query}` : ''}`
}

/** A film or series. Its poster travels to its page and back. */
export function Card({ title }: { title: Title }) {
  const { profile } = useMe()
  const to = titlePath(title.id)
  const travelling = useViewTransitionState(to)
  return (
    <Link to={to} viewTransition className="card" onPointerDown={() => expectTitle(profile.id, title.id)}>
      <Picture src={sized(title.image, 'w342')} className="poster" style={travelling ? { viewTransitionName: 'poster' } : undefined} />
      <span className="card-name" title={title.name}>{title.name}</span>
      {title.year && <span className="card-more">{title.year}</span>}
    </Link>
  )
}

export function Logo({ id, name, profile, image }: { id: string; name: string; profile: number; image?: string | null }) {
  const src = image ? `/api/picture?${new URLSearchParams({ profile: String(profile), id })}` : undefined
  return <Picture src={src} name={name} className="logo" />
}

export const platformPath = (id: number) => `/platform/${id}`

/** The square picture that people know a platform by. */
export function PlatformLogo({ platform, eager }: { platform: Platform; eager?: boolean }) {
  return <Picture src={platform.logo ?? undefined} name={platform.name} className="platform-logo" eager={eager} />
}

/** A line of cards that scrolls sideways, with buttons for those who do not
    know that it does. */
export function Row({ title, to, action, children, className = '' }: { title: string; to?: string; action?: ReactNode; children: ReactNode; className?: string }) {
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
  const move = (way: number) => list.current?.scrollBy({ left: way * list.current.clientWidth * 0.85, behavior: 'smooth' })
  const heading = useId()
  return (
    <section className={`row ${className}`} aria-labelledby={heading}>
      <div className="row-top">
        <h2 id={heading}>{title}</h2>
        {to && <Link to={to} viewTransition className="see-all">{t.seeAll}</Link>}
        {action}
      </div>
      <div className="row-frame">
        <ul ref={list} className="row-list">{children}</ul>
        <button className="row-move back" hidden={ends.start} onClick={() => move(-1)} aria-label={t.previous} tabIndex={-1}><ChevronLeft /></button>
        <button className="row-move on" hidden={ends.end} onClick={() => move(1)} aria-label={t.next} tabIndex={-1}><ChevronRight /></button>
      </div>
    </section>
  )
}

export function Choices<T extends string>({ of, value, choose, label, className = 'choices' }: { of: { id: T; text: string }[]; value: T; choose: (id: T) => void; label: string; className?: string }) {
  const group = useId()
  const chosen = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    const button = chosen.current
    const list = button?.parentElement
    if (button && list) list.scrollLeft = button.offsetLeft - (list.clientWidth - button.offsetWidth) / 2
  }, [])
  return (
    <div className={className} role="group" aria-label={label}>
      {of.map((c) => (
        <button key={c.id} ref={c.id === value ? chosen : undefined} className="choice" aria-pressed={c.id === value} onClick={() => choose(c.id)}>
          {c.id === value && <motion.span layoutId={group} className="mark" />}
          {c.text}
        </button>
      ))}
    </div>
  )
}

/** A question or a list over the page. Escape and the outside close it. */
export function Sheet({ title, close, children }: { title: string; close: () => void; children: ReactNode }) {
  const t = useSpeech()
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    dialog.current?.showModal()
    // Opening moves the focus to the first button, which closes.
    dialog.current?.querySelector<HTMLElement>('[data-first]')?.focus()
  }, [])
  const leave = () => {
    const d = dialog.current
    if (!d || d.classList.contains('leaving')) return
    d.classList.add('leaving')
    const done = () => d.close()
    Promise.all(d.getAnimations().map((a) => a.finished)).then(done, done)
  }
  return (
    <dialog
      ref={dialog}
      className="sheet"
      aria-label={title}
      onClose={close}
      onCancel={(e) => { e.preventDefault(); leave() }}
      onClick={(e) => { if (e.target === dialog.current) leave() }}
    >
      <div className="sheet-in">
        <div className="sheet-top">
          <h2>{title}</h2>
          <button className="button plain round" onClick={leave} aria-label={t.close}><X /></button>
        </div>
        {children}
      </div>
    </dialog>
  )
}

/** A password that can be read while typing it: mistakes are hard to see
    otherwise. */
export function PasswordField({ label, hint, value, change, fresh, focus }: { label: string; hint?: string; value: string; change: (v: string) => void; fresh?: boolean; focus?: boolean }) {
  const t = useSpeech()
  const id = useId()
  const [shown, setShown] = useState(false)
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <div className="secret">
        <input id={id} className="input" required minLength={fresh ? 8 : undefined} type={shown ? 'text' : 'password'} autoComplete={fresh ? 'new-password' : 'current-password'} autoCapitalize="none" spellCheck={false} data-first={focus} value={value} onChange={(e) => change(e.target.value)} />
        <button type="button" onClick={() => setShown(!shown)} aria-label={shown ? t.hidePassword : t.showPassword} title={shown ? t.hidePassword : t.showPassword}>{shown ? <EyeOff /> : <Eye />}</button>
      </div>
      {hint && <span className="hint">{hint}</span>}
    </div>
  )
}

/** Asks before something that cannot be undone. */
export function Sure({ title, hint, button, yes, close }: { title: string; hint: string; button: string; yes: () => Promise<void>; close: () => void }) {
  const t = useSpeech()
  const [failed, setFailed] = useState(false)
  return (
    <Sheet title={title} close={close}>
      <p className="quiet">{hint}</p>
      {failed && <p role="alert" className="alert">{t.wrong}. {t.wrongHint}</p>}
      <div className="form-end">
        <button className="button danger" onClick={() => { setFailed(false); yes().catch(() => setFailed(true)) }}>{button}</button>
        <button className="button" onClick={close}>{t.cancel}</button>
      </div>
    </Sheet>
  )
}

export const PALETTE = ['oklch(0.72 0.14 25)', 'oklch(0.78 0.13 65)', 'oklch(0.76 0.13 150)', 'oklch(0.76 0.1 210)', 'oklch(0.72 0.12 265)', 'oklch(0.74 0.13 335)']

export function Avatar({ profile, large }: { profile: Pick<NewProfile, 'name' | 'colour'>; large?: boolean }) {
  return (
    <span className="avatar" data-large={large} style={{ background: PALETTE[profile.colour % PALETTE.length] }} aria-hidden="true">
      {[...profile.name.trim()][0]?.toLocaleUpperCase() ?? ''}
    </span>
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
      <button className="button main" onClick={retry}>{t.retry}</button>
    </Message>
  )
}

export function NotFound() {
  const t = useSpeech()
  return (
    <div className="page">
      <Message icon={<CloudOff />} title={t.notFound}>
        <Link to="/" className="button main">{t.toHome}</Link>
      </Message>
    </div>
  )
}

/** Outside of everything, so without the chosen language. */
export function Oops() {
  return (
    <div className="message">
      <h2>Canapp</h2>
      <button className="button main" onClick={() => location.assign('/')}>Recharger / Reload</button>
    </div>
  )
}

export function PosterRowSkeleton() {
  return (
    <section className="row" aria-hidden="true">
      <div className="row-top"><div className="skeleton" style={{ width: '12rem', height: '1.75rem' }} /></div>
      <ul className="row-list">{Array.from({ length: 9 }, (_, i) => <li key={i}><div className="skeleton poster" /></li>)}</ul>
    </section>
  )
}
