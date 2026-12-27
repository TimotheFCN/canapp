import { createContext, useContext, useEffect, useEffectEvent, useRef, useState, type ReactNode } from 'react'

const RoomContext = createContext<(light: string | undefined) => void>(() => {})

/** What is on the screen lights the room: the address of a picture, or the
    colour of the person where there is none. */
export function Room({ colour, children }: { colour: string; children: ReactNode }) {
  const [light, setLight] = useState<string>()
  const wanted = light ?? colour
  // The last ones stay until the next has come up over them.
  const [layers, setLayers] = useState([wanted])
  if (layers.at(-1) !== wanted) setLayers([...layers.filter((of) => of !== wanted).slice(-2), wanted])
  return (
    <RoomContext value={setLight}>
      <div className="room" aria-hidden="true">
        {layers.map((of) => <Light key={of} of={of} last={of === wanted} alone={() => setLayers((now) => (now.at(-1) === of ? [of] : now))} />)}
      </div>
      {children}
    </RoomContext>
  )
}

/** Lights the room as long as this part of a page is there. */
export function useLight(light: string | null | undefined) {
  const set = useContext(RoomContext)
  useEffect(() => {
    set(light ?? undefined)
    return () => set(undefined)
  }, [set, light])
}

/** As long as it takes to come up, in base.css. */
const RISE = 700

/** Its side, in points. Made as large as the screen, it is soft without a blur
    that phones would draw again on every frame. */
const SIZE = 48
const wall = (share: number) => `oklch(0.15 0.014 275 / ${share})`

/** Draws the light and the wall it falls on: one layer, that nothing covers. */
function paint(canvas: HTMLCanvasElement, light: HTMLImageElement | string) {
  canvas.width = canvas.height = SIZE
  const brush = canvas.getContext('2d', { alpha: false })!
  brush.imageSmoothingQuality = 'high'
  brush.fillStyle = wall(1)
  brush.fillRect(0, 0, SIZE, SIZE)
  if (typeof light === 'string') {
    // One lamp on the left above the screen, one on its right.
    const { innerWidth: width, innerHeight: height } = window
    const far = Math.max(width, height)
    for (const [x, y, share] of [[0.12, -0.12, 0.62], [1.04, 0.34, 0.3]] as const) {
      brush.save()
      brush.translate(x * SIZE, y * SIZE)
      brush.scale((0.75 * far * SIZE) / width, (0.6 * far * SIZE) / height)
      const glow = brush.createRadialGradient(0, 0, 0, 0, 0, 0.74)
      glow.addColorStop(0, light)
      glow.addColorStop(1, light.replace(')', ' / 0)'))
      brush.globalAlpha = share
      brush.fillStyle = glow
      brush.fillRect(-9, -9, 18, 18)
      brush.restore()
    }
  } else {
    // Very small first, then larger and larger.
    let from: CanvasImageSource = light
    for (let size = 6; size < SIZE; size *= 2) {
      const step = document.createElement('canvas')
      step.width = step.height = size
      const small = step.getContext('2d')!
      small.imageSmoothingQuality = 'high'
      small.drawImage(from, 0, 0, size, size)
      from = step
    }
    brush.drawImage(from, 0, 0, SIZE, SIZE)
    // Stronger colours, and darker.
    brush.globalCompositeOperation = 'saturation'
    brush.fillStyle = 'rgb(255 0 0 / 0.3)'
    brush.fillRect(0, 0, SIZE, SIZE)
    brush.globalCompositeOperation = 'source-over'
    brush.fillStyle = 'rgb(0 0 0 / 0.3)'
    brush.fillRect(0, 0, SIZE, SIZE)
  }
  // Less light towards the bottom, where there is more to read.
  const shade = brush.createLinearGradient(0, 0, 0, SIZE)
  shade.addColorStop(0, wall(0.3))
  shade.addColorStop(0.65, wall(0.62))
  shade.addColorStop(1, wall(0.8))
  brush.fillStyle = shade
  brush.fillRect(0, 0, SIZE, SIZE)
}

function Light({ of, last, alone }: { of: string; last: boolean; alone: () => void }) {
  const picture = /^(https?:|\/)/.test(of)
  const canvas = useRef<HTMLCanvasElement>(null)
  const [on, setOn] = useState(false)
  useEffect(() => {
    let over = false
    const show = (light: HTMLImageElement | string) => {
      if (over) return
      paint(canvas.current!, light)
      setOn(true)
    }
    if (!picture) {
      const frame = requestAnimationFrame(() => show(of))
      return () => cancelAnimationFrame(frame)
    }
    const image = new Image()
    image.src = of
    image.decode().then(() => show(image), () => {})
    return () => { over = true }
  }, [picture, of])
  const covers = on && last
  const done = useEffectEvent(alone)
  useEffect(() => {
    if (!covers) return
    const timer = setTimeout(done, RISE)
    return () => clearTimeout(timer)
  }, [covers])
  return <canvas ref={canvas} className={on ? 'light there' : 'light'} />
}
