const two = (n: number) => String(n).padStart(2, '0')

/** Of a film: "1:02:03". */
export const clock = (seconds: number) => {
  const s = Math.max(0, Math.floor(seconds))
  return s < 3600
    ? `${Math.floor(s / 60)}:${two(s % 60)}`
    : `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`
}

/** Of a channel, behind live: "−34:12". Days are said by the date. */
export const late = (seconds: number) => `−${clock(seconds)}`
