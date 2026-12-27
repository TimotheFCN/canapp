import { ChevronRight } from 'lucide-react'
import type { ReactNode } from 'react'
import { Link } from 'react-router'

/** What goes together in the settings, one thing per line. */
export function Group({ title, hint, children }: { title?: string; hint?: string; children: ReactNode }) {
  return (
    <section className="group">
      {title && <h2>{title}</h2>}
      <ul className="lines">{children}</ul>
      {hint && <p className="quiet">{hint}</p>}
    </section>
  )
}

interface Said {
  icon?: ReactNode
  name: string
  /** Under the name. */
  more?: string | false | null
  alert?: string | false | null
  /** What is chosen now, at the other end. */
  value?: string
}

/** Leads to a page with `to`, does something with `act`, or only tells. */
export function Line({
  to,
  act,
  danger,
  end,
  ...said
}: Said & { to?: string; act?: (from: HTMLElement) => void; danger?: boolean; end?: ReactNode }) {
  const look = danger ? 'line danger' : 'line'
  const inside = (
    <>
      {said.icon}
      <span className="line-name">
        {said.name}
        {said.more && <span className="quiet">{said.more}</span>}
        {said.alert && <span className="alert">{said.alert}</span>}
      </span>
      {said.value !== undefined && <span className="line-value">{said.value}</span>}
    </>
  )
  return (
    <li>
      {to ? (
        <Link to={to} viewTransition className={look}>
          {inside}
          <ChevronRight className="line-on" aria-hidden="true" />
        </Link>
      ) : act ? (
        <button type="button" className={look} onClick={(e) => act(e.currentTarget)}>
          {inside}
          {!danger && <ChevronRight className="line-on" aria-hidden="true" />}
        </button>
      ) : (
        <div className={look}>
          {inside}
          {end}
        </div>
      )}
    </li>
  )
}

/** On or off. */
export function SwitchLine({ on, change, ...said }: Said & { on: boolean; change: (on: boolean) => void }) {
  return (
    <li>
      <label className="line">
        {said.icon}
        <span className="line-name">
          {said.name}
          {said.more && <span className="quiet">{said.more}</span>}
        </span>
        <input
          type="checkbox"
          role="switch"
          className="toggle"
          checked={on}
          onChange={(e) => change(e.target.checked)}
        />
      </label>
    </li>
  )
}
