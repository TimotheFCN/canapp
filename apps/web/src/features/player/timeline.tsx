import { useState, type PointerEvent } from 'react'
import { clock } from './times'

/** From the beginning of a film to its end. */
export function Timeline({
  time,
  duration,
  seek,
  label,
}: {
  time: number
  duration: number
  seek: (to: number) => void
  label: string
}) {
  // While held, the line follows the finger and not the film.
  const [held, setHeld] = useState<number>()
  const at = Math.min(Math.max(held ?? time, 0), duration)
  const follow = (e: PointerEvent<HTMLElement>) => {
    const { left, width } = e.currentTarget.getBoundingClientRect()
    setHeld(Math.min(1, Math.max(0, (e.clientX - left) / width)) * duration)
  }
  const release = () => {
    if (held !== undefined) {
      seek(held)
      setHeld(undefined)
    }
  }
  return (
    <div className="player-line">
      <span className="numbers">{clock(at)}</span>
      <div
        className="timeline"
        data-held={held !== undefined}
        style={{ '--share': duration > 0 ? at / duration : 0 }}
        onPointerDown={(e) => {
          if (e.button === 0) {
            e.currentTarget.setPointerCapture(e.pointerId)
            follow(e)
          }
        }}
        onPointerMove={(e) => {
          if (held !== undefined) follow(e)
        }}
        onPointerUp={release}
        onPointerCancel={() => setHeld(undefined)}
      >
        <input
          type="range"
          aria-label={label}
          aria-valuetext={clock(at)}
          min={0}
          max={Math.max(1, duration)}
          step={1}
          value={at}
          onChange={(e) => seek(Number(e.target.value))}
        />
        <span className="numbers timeline-time" aria-hidden="true">
          {clock(at)}
        </span>
      </div>
      <span className="numbers">{clock(duration)}</span>
    </div>
  )
}
