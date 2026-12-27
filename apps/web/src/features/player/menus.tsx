import { Captions, Volume2 } from 'lucide-react'
import { useState } from 'react'
import { Playback } from './playback'
import type { Playing, Quality, Track } from '../../api'
import { Menu, type Option, Options, Sheet, useCloseSheet } from '../../components/sheet'
import { type I18n, useI18n } from '../../i18n'
import { QUALITY } from '../../lib/quality'

/** The language, and what sets a track apart from the others: "Français",
    "Canada, audiodescription". What the file calls it is only shown if its
    language is unknown. */
function named(tracks: Track[], t: I18n): Option<number | null>[] {
  const usual = Object.keys(t.purpose)
  // The person's language first, the others in the order of the file.
  const languages = [t.language, ...tracks.map((track) => track.language)]
  const mine = [...tracks].sort(
    (a, b) =>
      languages.indexOf(a.language) - languages.indexOf(b.language) ||
      usual.indexOf(a.purpose) - usual.indexOf(b.purpose),
  )
  const all = mine.map((track, i) => {
    if (!track.language) return { text: track.name || t.track(i + 1), more: '' }
    const markets = new Set(
      tracks.filter((other) => other.market && other.language === track.language).map((other) => other.market),
    )
    return {
      text: t.spoken(track.language),
      more: [track.market && markets.size > 1 && t.market(track.market), t.purpose[track.purpose]]
        .filter(Boolean)
        .join(', '),
    }
  })
  return mine.map((track, i) => {
    const { text, more } = all[i]!
    const before = all.slice(0, i).filter((name) => name.text === text && name.more === more).length
    return {
      id: track.index,
      text: before ? `${text} ${before + 1}` : text,
      more: more && more[0]!.toLocaleUpperCase(t.language) + more.slice(1),
    }
  })
}

/** Of one of them, in a word that no other has. */
export function nameOf(tracks: Track[], index: number, t: I18n) {
  const track = named(tracks, t).find((o) => o.id === index)
  return [track?.text ?? t.subtitles, track?.more].filter(Boolean).join(', ')
}

/** `from`: the button that opens it. */
interface Opened {
  playing: Playing
  playback: Playback
  from: HTMLElement
  close: () => void
}

export function QualityMenu({ playing, playback, from, close }: Opened) {
  const t = useI18n()
  const automatic = !playing.qualities.some((q) => q === Playback.quality)
  const all: Option<Quality | undefined>[] = [
    { id: undefined, text: t.automatic, more: automatic ? QUALITY[playing.quality] : undefined },
    ...playing.qualities.map((id) => ({ id, text: QUALITY[id] })),
  ]
  return (
    <Menu
      title={t.quality}
      from={from}
      close={close}
      of={all}
      chosen={automatic ? undefined : Playback.quality}
      choose={playback.chooseQuality}
      below={hasOther(playing, playback) && <Other playing={playing} choose={playback.chooseOther} />}
    />
  )
}

/** A film has its versions on its page. */
export const hasOther = (playing: Playing, playback: Playback) => playback.channel && playing.versions.length > 1

/** The way out when a source shows something else than the programme. */
function Other({ playing, choose }: { playing: Playing; choose: () => void }) {
  const t = useI18n()
  const leave = useCloseSheet()
  return (
    <button
      type="button"
      className="option option-below"
      onClick={() => {
        choose()
        leave()
      }}
    >
      <span>{t.otherVersion}</span>
      <span className="quiet numbers">
        {playing.versions.indexOf(playing.version) + 1}/{playing.versions.length}
      </span>
    </button>
  )
}

export function SoundMenu({
  playing,
  playback,
  from,
  close,
  subtitles,
  chooseSubtitles,
}: Opened & { subtitles: number | null; chooseSubtitles: (track: Track | null) => void }) {
  const t = useI18n()
  // Another sound takes a moment to come: the choice shows at once.
  const [picked, setPicked] = useState<{ during: Playing; sound: number }>()
  const sound = picked?.during === playing ? picked.sound : (playing.audio_playing ?? null)
  const lists = {
    sound: {
      Icon: Volume2,
      text: t.sound,
      chosen: sound,
      of: named(playing.audio, t),
      choose: (index: number | null) => {
        if (index !== null) {
          setPicked({ during: playing, sound: index })
          playback.chooseSound(index)
        }
      },
    },
    subtitles: {
      Icon: Captions,
      text: t.subtitles,
      chosen: subtitles,
      of: [{ id: null, text: t.off }, ...named(playing.subtitles, t)],
      choose: (index: number | null) => chooseSubtitles(playing.subtitles.find((s) => s.index === index) ?? null),
    },
  }
  const both = playing.audio.length > 1 && playing.subtitles.length > 0
  const [shown, show] = useState<keyof typeof lists>(playing.audio.length > 1 ? 'sound' : 'subtitles')
  const list = lists[shown]
  const tabs = both && (
    <div className="tracks" role="tablist">
      {(['sound', 'subtitles'] as const).map((which) => {
        const { Icon, text, of, chosen } = lists[which]
        return (
          <button
            key={which}
            type="button"
            role="tab"
            className="track"
            aria-selected={which === shown}
            onClick={() => show(which)}
          >
            <Icon aria-hidden="true" />
            <span>{text}</span>
            <span>{of.find((o) => o.id === chosen)?.text}</span>
          </button>
        )
      })}
    </div>
  )
  return (
    <Sheet
      title={both ? t.soundAndSubtitles : list.text}
      from={from}
      wide={both ? '27rem' : undefined}
      close={close}
      above={tabs}
      lines={both ? Math.max(lists.sound.of.length, lists.subtitles.of.length) : undefined}
    >
      <Options key={shown} of={list.of} chosen={list.chosen} choose={list.choose} />
    </Sheet>
  )
}
