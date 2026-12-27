import { useEffect, useState } from 'react'

interface Cue {
  start: number
  end: number
  text: string
}

const seconds = (clock: string) => clock.split(':').reduce((total, part) => total * 60 + Number(part), 0)

/** Reads WebVTT. The last line may still be incomplete: it comes next time. */
function cuesOf(vtt: string): Cue[] {
  return vtt.replaceAll('\r', '').split('\n\n').flatMap((block) => {
    const lines = block.split('\n')
    const at = lines.findIndex((l) => l.includes('-->'))
    const times = lines[at]?.match(/([\d:.]+)\s+-->\s+([\d:.]+)/)
    if (!times) return []
    const text = lines.slice(at + 1).join('\n').replace(/<[^>]*>/g, '').replaceAll('&lt;', '<').replaceAll('&gt;', '>').replaceAll('&nbsp;', ' ').replaceAll('&amp;', '&').trim()
    return text ? [{ start: seconds(times[1]!), end: seconds(times[2]!), text }] : []
  })
}

/** Drawn by us, so that they look the same everywhere. */
export function Subtitles({ address, position, raised }: { address: string; position: () => number; raised: boolean }) {
  const [cues, setCues] = useState<Cue[]>([])
  const [text, setText] = useState('')
  useEffect(() => {
    let over = false
    // The file grows while the film is being received.
    const read = () => fetch(address).then((r) => (r.ok ? r.text() : '')).then((vtt) => { if (!over && vtt) setCues(cuesOf(vtt)) }, () => {})
    void read()
    const every = setInterval(read, 15_000)
    return () => { over = true; clearInterval(every) }
  }, [address])
  useEffect(() => {
    const every = setInterval(() => {
      const now = position()
      setText(cues.filter((c) => c.start <= now && now < c.end).map((c) => c.text).join('\n'))
    }, 100)
    return () => clearInterval(every)
  }, [cues, position])
  return text ? <p className="player-subtitles" data-raised={raised}><span>{text}</span></p> : null
}
