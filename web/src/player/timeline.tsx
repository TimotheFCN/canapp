import { useState, type PointerEvent } from 'react'

const HANDLE = 24

/** From `from` to `to`, of which only what is before `limit` exists. */
export function Timeline({ time, from, to, limit, ends: [first, last], seek, label, say }: {
  time: number; from: number; to: number; limit: number; ends: [string | undefined, string]; seek: (to: number) => void; label: string; say: (time: number) => string
}) {
  // While held, the line follows the finger and not the film.
  const [held, setHeld] = useState<number>()
  const at = Math.min(Math.max(held ?? time, from), to)
  const share = (value: number) => (to > from ? Math.min(1, Math.max(0, (value - from) / (to - from))) : 0)
  // Phones only let go of the exact handle: anywhere on the line is easier.
  const follow = (e: PointerEvent<HTMLElement>) => {
    const box = e.currentTarget.getBoundingClientRect()
    const reached = Math.min(1, Math.max(0, (e.clientX - box.left - HANDLE / 2) / (box.width - HANDLE)))
    setHeld(Math.min(from + reached * (to - from), limit))
  }
  const release = () => { if (held !== undefined) { seek(held); setHeld(undefined) } }
  return (
    <div className="player-line">
      <span className="numbers">{first ?? say(at)}</span>
      <div
        className="timeline" data-held={held !== undefined} style={{ '--share': share(at), '--limit': share(limit) }}
        onPointerDown={(e) => { if (e.button === 0) { e.currentTarget.setPointerCapture(e.pointerId); follow(e) } }}
        onPointerMove={(e) => { if (held !== undefined) follow(e) }} onPointerUp={release} onPointerCancel={() => setHeld(undefined)}
      >
        <input type="range" aria-label={label} aria-valuetext={say(at)} min={from} max={Math.max(from + 1, to)} step={1} value={at} onChange={(e) => seek(Number(e.target.value))} />
        <span className="numbers timeline-time" aria-hidden="true">{say(at)}</span>
      </div>
      <span className="numbers">{last}</span>
    </div>
  )
}
