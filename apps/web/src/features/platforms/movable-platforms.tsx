import { GripHorizontal } from 'lucide-react'
import { motion, type PanInfo } from 'motion/react'
import { useLayoutEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from 'react'
import type { Platform } from '../../api'
import { PlatformLogo } from '../../components/picture'
import { useI18n } from '../../i18n'

const moved = <T,>(list: T[], from: number, to: number) => {
  const next = [...list]
  next.splice(to, 0, ...next.splice(from, 1))
  return next
}

type Place = { x: number; y: number }

/** Platforms that can be moved, with a finger, a mouse or the arrows. */
export function MovablePlatforms({ platforms, save }: { platforms: Platform[]; save: (order: Platform[]) => void }) {
  const t = useI18n()
  /** While one is held: the order it would leave. The elements only change
      places once it is dropped, because browsers let go of one that does. */
  const [held, setHeld] = useState<Platform[]>()
  const latest = useRef<Platform[]>(undefined)
  const places = useRef<Place[]>([])
  const items = useRef(new Map<number, HTMLButtonElement>())
  /** Moved with the keyboard: it stays the one to move. */
  const follow = useRef<number>(undefined)
  useLayoutEffect(() => {
    if (follow.current !== undefined) items.current.get(follow.current)?.focus()
    follow.current = undefined
  }, [platforms])

  /** The middle of each place on the page, whatever is moving. */
  const look = () =>
    platforms.map(({ id }) => {
      const item = items.current.get(id)!.closest('li')!
      const list = item.parentElement!
      const box = list.getBoundingClientRect()
      return {
        x: box.left + scrollX + item.offsetLeft - list.offsetLeft + item.offsetWidth / 2,
        y: box.top + scrollY + item.offsetTop - list.offsetTop + item.offsetHeight / 2,
      }
    })
  const drag = (platform: Platform, { point }: PanInfo) => {
    const order = latest.current ?? platforms
    const far = places.current.map(({ x, y }) => Math.hypot(point.x - x, point.y - y))
    const [from, to] = [order.indexOf(platform), far.indexOf(Math.min(...far))]
    if (from !== to) setHeld((latest.current = moved(order, from, to)))
  }
  const drop = () => {
    if (latest.current) save(latest.current)
    latest.current = undefined
    setHeld(undefined)
  }
  const press = (event: KeyboardEvent, from: number) => {
    const all = look()
    const columns = all.filter(({ y }) => Math.abs(y - (all[0]?.y ?? 0)) < 4).length
    const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }[event.key]
    if (by === undefined) return
    event.preventDefault()
    const to = Math.max(0, Math.min(from + by, platforms.length - 1))
    if (to === from) return
    follow.current = platforms[from]?.id
    save(moved(platforms, from, to))
  }

  return platforms.map((p, i) => {
    const style: CSSProperties | undefined = held && { order: held.indexOf(p) }
    return (
      <motion.li
        key={p.id}
        style={style}
        layout
        drag
        dragSnapToOrigin
        dragMomentum={false}
        whileDrag={{ scale: 1.12, zIndex: 2 }}
        transition={{ duration: 0.22, ease: [0.23, 1, 0.32, 1] }}
        onDragStart={() => {
          places.current = look()
        }}
        onDrag={(_, info) => drag(p, info)}
        onDragEnd={drop}
      >
        <button
          ref={(button) => {
            if (button) items.current.set(p.id, button)
            else items.current.delete(p.id)
          }}
          className="card"
          aria-label={t.placeOf(p.name, i + 1, platforms.length)}
          onKeyDown={(event) => press(event, i)}
        >
          <PlatformLogo platform={p} eager />
          <GripHorizontal aria-hidden="true" />
        </button>
      </motion.li>
    )
  })
}
