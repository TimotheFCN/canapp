import { useEffect, useRef } from 'react'

/** A few pills, one of them chosen. The chosen one is scrolled into view. */
export function Choices<T extends string>({
  of,
  value,
  choose,
  label,
  className = 'choices',
  off,
}: {
  of: { id: T; text: string }[]
  value: T
  choose: (id: T) => void
  label: string
  className?: string
  /** Something else is chosen, beside them. */
  off?: boolean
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
          aria-pressed={c.id === value && !off}
          onClick={() => choose(c.id)}
        >
          {c.text}
        </button>
      ))}
    </div>
  )
}
