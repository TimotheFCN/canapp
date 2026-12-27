import { ChevronLeft, ChevronRight } from 'lucide-react'
import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { Link } from 'react-router'
import { useI18n } from '../i18n'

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
  const t = useI18n()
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
