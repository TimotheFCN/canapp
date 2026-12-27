import { Check } from 'lucide-react'
import type { Playing, Quality, Track } from '../api'
import type { Speech } from '../i18n'
import { useSpeech } from '../me'
import { QUALITY, Sheet } from '../parts'
import { Playback } from './playback'

/** Short names, as streaming apps write them: "Français (Canada)". What the file calls a track is only shown if its language is unknown. */
function named(tracks: Track[], t: Speech) {
  const usual = Object.keys(t.purpose)
  // The person's language first, the others in the order of the file.
  const languages = [t.language, ...tracks.map((track) => track.language)]
  const mine = [...tracks].sort((a, b) => languages.indexOf(a.language) - languages.indexOf(b.language) || usual.indexOf(a.purpose) - usual.indexOf(b.purpose))
  const names = mine.map((track, i) => {
    const markets = new Set(tracks.filter((other) => other.market && other.language === track.language).map((other) => other.market))
    if (!track.language) return track.name || t.track(i + 1)
    const more = [track.market && markets.size > 1 && t.market(track.market), t.purpose[track.purpose]].filter(Boolean).join(', ')
    return t.spoken(track.language) + (more && ` (${more})`)
  })
  return mine.map((track, i) => {
    const before = names.slice(0, i).filter((name) => name === names[i]).length
    return { id: track.index as number | null, text: before ? `${names[i]} ${before + 1}` : names[i]! }
  })
}

function Options<T>({ of, chosen, choose }: { of: { id: T; text: string }[]; chosen: T; choose: (id: T) => void }) {
  return (
    <ul className="options">
      {of.map(({ id, text }) => (
        <li key={String(id)}>
          <button className="option" aria-pressed={id === chosen} onClick={() => choose(id)}>
            <span>{text}</span>
            {id === chosen && <Check aria-hidden="true" />}
          </button>
        </li>
      ))}
    </ul>
  )
}

export function QualitySheet({ playing, playback, close }: { playing: Playing; playback: Playback; close: () => void }) {
  const t = useSpeech()
  const all: { id?: Quality; text: string }[] = [{ text: t.automatic }, ...playing.qualities.map((id) => ({ id, text: QUALITY[id] }))]
  const chosen = all.find((q) => q.id === Playback.quality)?.id
  return (
    <Sheet title={t.quality} close={close}>
      <Options of={all.map(({ id, text }) => ({ id, text }))} chosen={chosen} choose={(id) => { close(); playback.chooseQuality(id) }} />
    </Sheet>
  )
}

export function SoundSheet({ playing, playback, subtitles, chooseSubtitles, close }: {
  playing: Playing; playback: Playback; subtitles: number | null; chooseSubtitles: (track: Track | null) => void; close: () => void
}) {
  const t = useSpeech()
  return (
    <Sheet title={t.soundAndSubtitles} close={close}>
      <fieldset className="tracks">
        <legend>{t.sound}</legend>
        <Options of={named(playing.audio, t)} chosen={playing.audio_playing ?? null} choose={(index) => index !== null && playback.chooseSound(index)} />
      </fieldset>
      {playing.subtitles.length > 0 && (
        <fieldset className="tracks">
          <legend>{t.subtitles}</legend>
          <Options of={[{ id: null, text: t.none }, ...named(playing.subtitles, t)]} chosen={subtitles} choose={(index) => chooseSubtitles(playing.subtitles.find((s) => s.index === index) ?? null)} />
        </fieldset>
      )}
    </Sheet>
  )
}
