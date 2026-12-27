import { useCallback, useEffect, useLayoutEffect, useState, type RefObject } from 'react'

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

/** The iPhone has its own player for full screen, the same in every browser: it
    turns with the phone, and people know its buttons. What its browsers offer
    for a whole page is made for larger screens. */
export const ITS_OWN =
  'webkitSetPresentationMode' in HTMLVideoElement.prototype && Math.min(screen.width, screen.height) < 600

/** `itsOwn`: in the player of the iPhone, which only shows the video element. */
export function useFullscreen(frame: RefObject<HTMLElement | null>) {
  const [full, setFull] = useState(false)
  useEffect(() => {
    const over = new AbortController()
    const video = frame.current!.querySelector('video')!
    document.addEventListener('fullscreenchange', () => setFull(!!document.fullscreenElement), over)
    video.addEventListener('webkitbeginfullscreen', () => setFull(true), over)
    video.addEventListener('webkitendfullscreen', () => setFull(false), over)
    return () => over.abort()
  }, [frame])
  const change = useCallback(() => {
    const video = frame.current!.querySelector('video') as HTMLVideoElement & { webkitEnterFullscreen?: () => void }
    if (ITS_OWN || !document.documentElement.requestFullscreen) video.webkitEnterFullscreen?.()
    else if (document.fullscreenElement) void document.exitFullscreen()
    else {
      // Phones that can turn the picture do. Computers refuse.
      const { orientation } = screen as { orientation?: { lock?: (to: string) => Promise<void> } }
      frame.current
        ?.requestFullscreen()
        .then(() => orientation?.lock?.('landscape'))
        .catch(() => {})
    }
  }, [frame])
  return { full, change, itsOwn: full && ITS_OWN }
}
