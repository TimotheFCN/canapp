export interface Cue {
  start: number
  end: number
  text: string
}

const seconds = (clock: string) => clock.split(':').reduce((total, part) => total * 60 + Number(part), 0)

/** Reads WebVTT. The last line may still be incomplete: it comes next time. */
export function cuesOf(vtt: string): Cue[] {
  return vtt.replaceAll('\r', '').split('\n\n').flatMap((block) => {
    const lines = block.split('\n')
    const at = lines.findIndex((l) => l.includes('-->'))
    const times = lines[at]?.match(/([\d:.]+)\s+-->\s+([\d:.]+)/)
    if (!times) return []
    const text = lines.slice(at + 1).join('\n').replace(/<[^>]*>/g, '').replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&nbsp;', ' ').replaceAll('&amp;', '&').trim()
    return text ? [{ start: seconds(times[1]!), end: seconds(times[2]!), text }] : []
  })
}
