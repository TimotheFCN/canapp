import { useEffect, useState } from 'react'
import { ITS_OWN } from './shape'

interface Cue {
  start: number
  end: number
  text: string
}

const seconds = (clock: string) => clock.split(':').reduce((total, part) => total * 60 + Number(part), 0)

/** Reads WebVTT. The last line may still be incomplete: it comes next time. */
function cuesOf(vtt: string): Cue[] {
  return vtt
    .replaceAll('\r', '')
    .split('\n\n')
    .flatMap((block) => {
      const lines = block.split('\n')
      const at = lines.findIndex((l) => l.includes('-->'))
      const times = lines[at]?.match(/([\d:.]+)\s+-->\s+([\d:.]+)/)
      if (!times) return []
      const text = lines
        .slice(at + 1)
        .join('\n')
        .replace(/<[^>]*>/g, '')
        .replaceAll('&lt;', '<')
        .replaceAll('&gt;', '>')
        .replaceAll('&nbsp;', ' ')
        .replaceAll('&amp;', '&')
        .trim()
      return text ? [{ start: seconds(times[1]!), end: seconds(times[2]!), text }] : []
    })
}

/** An element keeps its tracks for ever: one for each name. */
const trackOf = (video: HTMLVideoElement, name: string, language: string) =>
  [...video.textTracks].find((track) => track.label === name) ?? video.addTextTrack('subtitles', name, language)

/** Drawn by us, so that they look the same everywhere. The player of the iPhone
    (`itsOwn`) only shows those that it is given. */
export function Subtitles({
  address,
  name,
  language,
  video,
  position,
  raised,
  itsOwn,
}: {
  address: string
  name: string
  language: string
  video: () => HTMLVideoElement
  position: () => number
  raised: boolean
  itsOwn: boolean
}) {
  const [cues, setCues] = useState<Cue[]>([])
  const [text, setText] = useState('')
  useEffect(() => {
    let next: ReturnType<typeof setTimeout>
    let over = false
    // The file grows while the film is being received: often read at first, until
    // it is well ahead.
    const read = async () => {
      const vtt = await fetch(address).then(
        (r) => (r.ok ? r.text() : ''),
        () => '',
      )
      if (over) return
      const all = cuesOf(vtt)
      if (all.length > 0) setCues(all)
      next = setTimeout(read, (all.at(-1)?.end ?? 0) < position() + 60 ? 2_500 : 15_000)
    }
    void read()
    return () => {
      over = true
      clearTimeout(next)
    }
  }, [address, position])
  useEffect(() => {
    if (itsOwn) return
    const every = setInterval(() => {
      const now = position()
      setText(
        cues
          .filter((c) => c.start <= now && now < c.end)
          .map((c) => c.text)
          .join('\n'),
      )
    }, 100)
    return () => clearInterval(every)
  }, [cues, position, itsOwn])
  // Before it opens, or it has no button for them.
  useEffect(() => {
    if (!ITS_OWN || cues.length === 0) return
    const track = trackOf(video(), name, language)
    for (const c of cues)
      track.addCue(new VTTCue(c.start, c.end, c.text.replaceAll('&', '&amp;').replaceAll('<', '&lt;')))
    return () => {
      // A copy: the list changes as cues leave it.
      for (const cue of Array.from(track.cues ?? [])) track.removeCue(cue)
    }
  }, [name, language, video, cues])
  useEffect(() => {
    if (!ITS_OWN) return
    const track = trackOf(video(), name, language)
    track.mode = itsOwn ? 'showing' : 'hidden'
    return () => {
      track.mode = 'disabled'
    }
  }, [itsOwn, name, language, video])
  return text && !itsOwn ? (
    <p className="player-subtitles" data-raised={raised}>
      <span>{text}</span>
    </p>
  ) : null
}
