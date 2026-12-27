import { useCallback, useEffect, useLayoutEffect, useState, type PointerEvent, type RefObject } from 'react'

/** How the player is laid out: `tall`, a phone held upright, with the controls
    under the picture; `low`, a phone on its side, with little height; `wide`,
    everything else. */
export type Shape = 'tall' | 'low' | 'wide'

export function useShape(frame: RefObject<HTMLElement | null>): Shape {
  const [shape, setShape] = useState<Shape>('wide')
  useLayoutEffect(() => {
    const look = () => {
      const { offsetWidth: width, offsetHeight: height } = frame.current!
      setShape(height > width ? 'tall' : height < 520 ? 'low' : 'wide')
    }
    look()
    const size = new ResizeObserver(look)
    size.observe(frame.current!)
    return () => size.disconnect()
  }, [frame])
  return shape
}

const UPRIGHT = matchMedia('(orientation: portrait)')

/** iPhones only put the bare video in full screen, at the same size and without
    our buttons. There, the player turns on its side and fills the screen, even
    when the phone does not turn by itself. On its side already, it does. */
export function useFullscreen(frame: RefObject<HTMLElement | null>) {
  const [full, setFull] = useState(false)
  const [upright, setUpright] = useState(UPRIGHT.matches)
  const own = !document.documentElement.requestFullscreen
  useEffect(() => {
    const over = new AbortController()
    document.addEventListener('fullscreenchange', () => setFull(!!document.fullscreenElement), over)
    UPRIGHT.addEventListener('change', () => {
      setUpright(UPRIGHT.matches)
      if (own) setFull(false)
    }, over)
    return () => over.abort()
  }, [own])
  const turned = own && full
  // Menus are drawn above the page, and turn by themselves.
  useLayoutEffect(() => {
    document.documentElement.toggleAttribute('data-turned', turned)
    return () => document.documentElement.removeAttribute('data-turned')
  }, [turned])
  const change = useCallback(() => {
    if (own) setFull((full) => !full && UPRIGHT.matches)
    else if (document.fullscreenElement) void document.exitFullscreen()
    else {
      // Phones that can turn the picture do. Computers refuse.
      const { orientation } = screen as { orientation?: { lock?: (to: string) => Promise<void> } }
      frame.current?.requestFullscreen().then(() => orientation?.lock?.('landscape')).catch(() => {})
    }
  }, [frame, own])
  return { full, change, possible: !own || upright }
}

/** Where a pointer is on a line, which can be turned with the player. */
export function onLine(e: PointerEvent<HTMLElement>) {
  const box = e.currentTarget.getBoundingClientRect()
  return box.height > box.width
    ? { x: e.clientY - box.top, y: box.right - e.clientX, width: box.height }
    : { x: e.clientX - box.left, y: e.clientY - box.top, width: box.width }
}
