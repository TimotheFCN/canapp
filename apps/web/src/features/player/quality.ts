import Hls from 'hls.js/light'
import type { Quality } from '../../api'

/** Chrome counts its pixels after the zoom of the page: this is that zoom. A
    panel beside the page also makes it narrower, but leaves whole pixels. */
function zoom() {
  if (!/Chrome\//.test(navigator.userAgent)) return 1
  const ratio = outerWidth / innerWidth || 1
  return ratio < 1 || !Number.isInteger(devicePixelRatio) ? ratio : 1
}

/** The highest that is worth receiving. More than Full HD shows on anything
    larger than a phone, as soon as there are more lines. */
export function screenQuality(): Quality {
  const side = Math.min(screen.width, screen.height)
  const lines = (side * devicePixelRatio) / zoom()
  return lines > 1210 && side >= 500 ? 'uhd' : lines > 800 ? 'fhd' : 'hd'
}

/** Best first. Below, a slow network is not the only thing one sees. */
const STEPS: Quality[] = ['uhd', 'fhd', 'hd']

export const lowest = (...all: (Quality | undefined)[]) => STEPS.findLast((q) => all.includes(q))

/** The best of these that is less than this one. */
export const below = (quality: Quality, qualities: Quality[]) =>
  STEPS.find((q, i) => i > STEPS.indexOf(quality) && STEPS.includes(quality) && qualities.includes(q))

/** Parts in a row that took longer to come than to watch. */
const LATE_PARTS = 3
/** Seconds ready, with which a slow part does not matter. */
const ENOUGH = 10
/** Of one part that does not come. */
const LONGEST = 6
/** A source that breaks stops the picture once, and the server notices. */
const [STOPS, WITHIN] = [3, 120_000]
/** The picture also stops after a jump. */
const AFTER_JUMP = 5000

/** Watches one stream, and says once that the network is too slow for it. */
export class Slowness {
  #late = 0
  /** The part on its way: its length, and for how many seconds it was seen to
      come. Counted, because a computer can sleep meanwhile. */
  #coming: { length: number; seconds: number } | undefined
  #stops: number[] = []
  #jumped = performance.now()
  #told = false

  /** `ahead`: how many seconds are ready to be watched. */
  constructor(
    hls: Hls,
    private readonly ahead: () => number,
    private readonly tell: () => void,
  ) {
    hls.on(Hls.Events.FRAG_LOADING, (_, { frag }) => {
      this.#coming = typeof frag.sn === 'number' ? { length: frag.duration, seconds: 0 } : undefined
    })
    hls.on(Hls.Events.FRAG_LOADED, (_, { frag }) => {
      this.#coming = undefined
      if (typeof frag.sn !== 'number') return
      const { start, end } = frag.stats.loading
      const late = end - start > frag.duration * 1000 && this.ahead() < ENOUGH
      this.#late = late ? this.#late + 1 : 0
      if (this.#late >= LATE_PARTS) this.#say()
    })
  }

  /** Every second. */
  tick() {
    const part = this.#coming
    if (part && ++part.seconds > Math.max(LONGEST, part.length * 2) && this.ahead() < ENOUGH) this.#say()
  }

  jumped() {
    this.#jumped = performance.now()
    this.#coming = undefined
    this.#late = 0
  }

  stopped() {
    const now = performance.now()
    if (now - this.#jumped < AFTER_JUMP) return
    this.#stops = [...this.#stops.filter((at) => now - at < WITHIN), now]
    if (this.#stops.length >= STOPS) this.#say()
  }

  #say() {
    if (this.#told) return
    this.#told = true
    this.tell()
  }
}
