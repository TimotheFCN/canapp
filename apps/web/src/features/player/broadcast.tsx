import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent } from 'react'
import { late } from './times'
import type { Programme } from '../../api'
import { useI18n } from '../../i18n'

type Block = Pick<Programme, 'start' | 'stop'>

/** Close enough to the start of a programme, or to the present, to mean it. */
const NEAR = 9
/** Where the picture stays while time goes by, as shares of the width. */
const [LEFT, RIGHT] = [0.12, 0.8]
/** Holding the pointer this close to an end moves the days along. */
const END = 56

const STILL = matchMedia('(prefers-reduced-motion: reduce)')

/** A phone shows an hour, a television almost three. */
const perPixel = (width: number) => (width < 700 ? 10 : 7.5)

interface Pointer {
  x: number
  /** Where the line was pressed, while it is. */
  held?: number
  /** Moved since then. */
  moved?: boolean
}

/** The days of a channel, side by side, always at the same scale: a small move
    is the same few minutes whether a programme is short or long, and nothing
    ends where a programme does. The names are under the hand: written along the
    line, those of short programmes are only noise. */
export function Broadcast({
  time,
  now,
  oldest,
  programmes,
  live,
  seek,
  toLive,
}: {
  time: number
  now: number
  oldest: number
  programmes: Programme[]
  live: boolean
  seek: (to: number) => void
  toLive: () => void
}) {
  const t = useI18n()
  const line = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  useLayoutEffect(() => {
    const size = new ResizeObserver(([e]) => setWidth(e!.contentRect.width))
    size.observe(line.current!)
    return () => size.disconnect()
  }, [])
  const scale = perPixel(width)
  const span = width * scale

  const [pointer, setPointer] = useState<Pointer>()
  const held = pointer?.held !== undefined
  // A person looks at other hours than those of the picture.
  const [away, setAway] = useState(false)
  // The moment at the left end.
  const [view, setView] = useState<number>()
  const left = view ?? time - span * 0.7
  const pan = (by: number) =>
    setView((view = left) => {
      const first = Math.min(oldest, now - span) - span * 0.1
      return Math.max(first, Math.min(view + by * scale, now - span * 0.6))
    })

  // It follows the picture, and glides back to it.
  useEffect(() => {
    if (!width || held || away) return
    const target = Math.min(Math.max(left, time - span * RIGHT), time - span * LEFT)
    const far = target - left
    if (view !== undefined && Math.abs(far) < 0.01) return
    const frame = requestAnimationFrame(() =>
      setView(STILL.matches || Math.abs(far) < 2 * scale ? target : left + far * 0.2),
    )
    return () => cancelAnimationFrame(frame)
  })
  useEffect(() => {
    if (!away || held) return
    const back = setTimeout(() => setAway(false), 5000)
    return () => clearTimeout(back)
  }, [away, held, view])

  // Held at an end, the days go by.
  const x = pointer?.x ?? 0
  const push = !held || !pointer?.moved ? 0 : x < END ? (x - END) / END : x > width - END ? (x - width + END) / END : 0
  const panning = useRef(pan)
  useEffect(() => {
    panning.current = pan
  })
  useEffect(() => {
    if (!push) return
    let before = performance.now()
    let frame = requestAnimationFrame(function move(when) {
      panning.current(Math.sign(push) * Math.min(1, push * push) * 0.6 * (when - before))
      before = when
      frame = requestAnimationFrame(move)
    })
    return () => cancelAnimationFrame(frame)
  }, [push])

  // A wheel moves the hours, and not the page.
  useEffect(() => {
    const element = line.current!
    const turn = (e: WheelEvent) => {
      e.preventDefault()
      setAway(true)
      panning.current(Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : -e.deltaY)
    }
    element.addEventListener('wheel', turn, { passive: false })
    return () => element.removeEventListener('wheel', turn)
  }, [])

  /** What the pointer means: a moment, the start of a programme, or live. */
  const aimAt = ({ x }: Pointer) => {
    const moment = left + x * scale
    if (moment > now - NEAR * scale) return { moment: now, live: true }
    const start = programmes.find((p) => Math.abs(p.start - moment) < NEAR * scale)?.start
    return { moment: Math.max(oldest, start ?? moment), live: false }
  }
  const aim = pointer && width > 0 ? aimAt(pointer) : undefined
  const shown = held && aim ? aim.moment : time
  const place = (moment: number) => (moment - left) / scale

  const point = (e: PointerEvent<HTMLElement>, press: boolean) => {
    const x = e.clientX - e.currentTarget.getBoundingClientRect().left
    setPointer((before) => {
      const held = press ? x : before?.held
      return { x, held, moved: held !== undefined && (before?.moved || Math.abs(x - held) > 4) }
    })
  }
  const release = (e: PointerEvent<HTMLElement>) => {
    if (!held || !aim) return
    setPointer(e.pointerType === 'mouse' ? { x } : undefined)
    setAway(false)
    if (aim.live) toLive()
    else seek(aim.moment)
  }

  const blocks: Block[] = programmes.length > 0 ? programmes : halfHours(left, span)
  const aimed = aim && programmes.find((p) => p.start <= aim.moment && aim.moment < p.stop)
  const on = programmes.find((p) => p.start <= time && time < p.stop)

  return (
    <div
      className="broadcast"
      ref={line}
      data-held={held}
      onPointerDown={(e) => {
        if (e.button === 0) {
          e.currentTarget.setPointerCapture(e.pointerId)
          setView(left)
          point(e, true)
        }
      }}
      onPointerMove={(e) => {
        if (held || e.pointerType === 'mouse') point(e, false)
      }}
      onPointerUp={release}
      onPointerCancel={() => setPointer(undefined)}
      onPointerLeave={() => {
        if (!held) setPointer(undefined)
      }}
    >
      <input
        type="range"
        aria-label={t.position}
        min={Math.floor(oldest)}
        max={Math.ceil(now)}
        step={1}
        value={shown}
        onChange={(e) => seek(Number(e.target.value))}
        aria-valuetext={[t.moment(time), on?.title, live ? t.isLive : t.late(late(now - time))]
          .filter(Boolean)
          .join(', ')}
      />
      <div className="broadcast-view" aria-hidden="true">
        {width > 0 &&
          blocks
            .filter((p) => p.stop > left && p.start < left + span)
            .map((p) => {
              const start = place(p.start)
              const mine = p.start <= shown && shown < p.stop
              const share = (moment: number) =>
                `${Math.min(1, Math.max(0, (moment - p.start) / (p.stop - p.start))) * 100}%`
              return (
                <span
                  key={p.start}
                  className="broadcast-block"
                  style={{
                    left: start,
                    width: place(p.stop) - start,
                    '--from': share(oldest),
                    '--seen': share(mine ? shown : oldest),
                    '--to': share(now),
                  }}
                />
              )
            })}
        <span className="broadcast-handle" style={{ left: place(shown) }} />
      </div>
      {aim && (
        <span className="broadcast-bubble" style={{ '--aim': `${place(aim.moment)}px` }} aria-hidden="true">
          <span>
            <strong className="numbers">{aim.live ? t.isLive : t.moment(aim.moment)}</strong>
            {!aim.live && <span className="numbers">{late(now - aim.moment)}</span>}
          </span>
          {aimed && <span>{aimed.title}</span>}
        </span>
      )}
    </div>
  )
}

/** Without a guide, the hours themselves. */
function halfHours(from: number, span: number): Block[] {
  const half = 1800
  const first = Math.floor(from / half) * half
  return Array.from({ length: Math.ceil(span / half) + 1 }, (_, i) => ({
    start: first + i * half,
    stop: first + (i + 1) * half,
  }))
}
