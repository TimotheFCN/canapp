import { useQuery } from '@tanstack/react-query'
import Hls, { type HlsConfig } from 'hls.js'
import { ArrowLeft, Captions, Check, ChevronDown, ChevronUp, CirclePlay, Maximize, Minimize, MonitorPlay, Pause, Play, RotateCcw, RotateCw, SkipForward, TriangleAlert, Volume2, VolumeX } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { api, personalChanged, queries, type Playing, type PlayRequest, type Refusal, type Track } from '../api'
import type { Speech } from '../i18n'
import { useMe, useSpeech } from '../me'
import { playPath, Sheet } from '../parts'
import { cuesOf, type Cue } from '../subtitles'
import { OnAir } from './home'

/** What this browser can show, without converting the picture. */
const CODECS = (() => {
  const can = (type: string) => Hls.getMediaSource()?.isTypeSupported(`video/mp4; codecs="${type}"`) ?? false
  const types = { h264: 'avc1.640028', hevc: 'hvc1.1.6.L120.B0', av1: 'av01.0.08M.08', vp9: 'vp09.00.40.08' }
  return Object.entries(types).filter(([, type]) => can(type)).map(([name]) => name)
})()

/** hls.js asks for the list again after the length of a part. A film is received
    faster than that, and its parts can be long: ask every two seconds, or the
    picture stops at the end of the first one. */
class EagerLoader extends Hls.DefaultConfig.loader {
  override load(...[context, config, callbacks]: Parameters<InstanceType<typeof Hls.DefaultConfig.loader>['load']>) {
    super.load(context, config, {
      ...callbacks,
      onSuccess: (response, ...rest) => {
        if (typeof response.data === 'string') response.data = response.data.replace(/(?<=#EXT-X-TARGETDURATION:)\d+/, '2')
        callbacks.onSuccess(response, ...rest)
      },
    })
  }
}

/** How far the picture was received without a gap. */
function receivedUntil(v: HTMLVideoElement): number {
  for (let i = 0; i < v.buffered.length; i++) {
    if (v.buffered.start(i) <= v.currentTime + 0.5 && v.currentTime <= v.buffered.end(i)) return v.buffered.end(i)
  }
  return v.currentTime
}

/** Waits until the picture reaches a moment, or stops because nothing is left. */
async function shownUntil(v: HTMLVideoElement, moment: number, over: () => boolean) {
  while (!over() && v.currentTime < moment && receivedUntil(v) - v.currentTime > 0.3) await new Promise((done) => setTimeout(done, 100))
}

function screenQuality(): PlayRequest['screen'] {
  const lines = Math.min(screen.width, screen.height) * devicePixelRatio
  return lines > 1500 ? 'uhd' : lines > 800 ? 'fhd' : 'hd'
}

/** The server gives one stream to each window, so changing channel works even
    when the subscription allows only one. */
const WINDOW = Array.from(crypto.getRandomValues(new Uint32Array(4)), (n) => n.toString(36)).join('')

const stop = (id: string) => void fetch(`/api/stop/${id}`, { method: 'POST', keepalive: true })

const clock = (seconds: number) => {
  const s = Math.max(0, Math.floor(seconds))
  const two = (n: number) => String(n).padStart(2, '0')
  return s < 3600 ? `${Math.floor(s / 60)}:${two(s % 60)}` : `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`
}

export function Player() {
  const { id = '' } = useParams()
  const [query] = useSearchParams()
  const number = (name: string) => (query.has(name) ? Number(query.get(name)) : undefined)
  const wanted = { season: number('season'), number: number('number'), version: number('version'), at: number('at') ?? 0 }
  return <Screen key={`${id} ${query}`} id={id} wanted={wanted} />
}

type Trouble = Refusal | { reason: 'wrong' }

function Screen({ id, wanted }: { id: string; wanted: { season?: number; number?: number; version?: number; at: number } }) {
  const t = useSpeech()
  const go = useNavigate()
  const { profile } = useMe()
  const page = useQuery(queries.title(profile.id, id))
  const live = id.startsWith('live:')
  const video = useRef<HTMLVideoElement>(null)
  const frame = useRef<HTMLDivElement>(null)

  const [playing, setPlaying] = useState<Playing>()
  const [trouble, setTrouble] = useState<Trouble>()
  const [waiting, setWaiting] = useState(true)
  const [paused, setPaused] = useState(false)
  const [muted, setMuted] = useState(false)
  const [time, setTime] = useState(0)
  const [behind, setBehind] = useState(0)
  const [ended, setEnded] = useState(false)
  const [menu, setMenu] = useState(false)
  const [subtitles, setSubtitles] = useState<number | null>()
  const attempts = useRef(0)
  /** Paused by the person, and not by a fault. */
  const held = useRef(false)
  const latest = useRef(0)
  /** Versions that failed here. */
  const avoid = useRef<number[]>([])
  /** The picture stands still until the new one is there. */
  const moving = useRef(false)
  const current = useRef<string>(undefined)

  const request = useCallback((at: number, audio?: number): PlayRequest => ({
    profile: profile.id, title: id, season: wanted.season, number: wanted.number, version: wanted.version, at: Math.floor(at), audio,
    codecs: CODECS, screen: screenQuality(), avoid: avoid.current, player: WINDOW,
  }), [id, profile.id, wanted.season, wanted.number, wanted.version])

  /** Plays from there. Any earlier request that is still running is dropped. */
  const start = useCallback(async (at: number, audio?: number) => {
    const mine = ++latest.current
    moving.current = true
    // The old picture stops where it is while the new one is on its way.
    video.current?.pause()
    held.current = false
    setWaiting(true)
    setTrouble(undefined)
    setEnded(false)
    setTime(at)
    const body = request(at, audio)
    try {
      const answer = await api.POST('/api/play', { body })
      if (mine !== latest.current) {
        if (answer.data) stop(answer.data.id)
        return
      }
      if (answer.data) {
        current.current = answer.data.id
        setPlaying(answer.data)
      } else {
        setTrouble((answer.error as Refusal | undefined) ?? { reason: 'wrong' })
      }
    } catch {
      if (mine === latest.current) setTrouble({ reason: 'wrong' })
    }
  }, [request])

  /** The stream failed: gets another one while what was received is still
      showing, and changes when that is over. */
  const replace = useCallback(async (old: Playing) => {
    const v = video.current!
    const mine = ++latest.current
    const over = () => mine !== latest.current
    const end = live ? 0 : old.at + receivedUntil(v)
    const answer = await api.POST('/api/play', { body: request(Math.max(0, end - 1)) }).catch(() => undefined)
    if (over()) {
      if (answer?.data) stop(answer.data.id)
      return
    }
    if (answer?.data) current.current = answer.data.id
    // A channel is behind already, so it changes at once.
    if (!answer?.data || !live) await shownUntil(v, answer?.data ? answer.data.at - old.at : Infinity, over)
    if (over()) return
    if (answer?.data) setPlaying(answer.data)
    // Perhaps it was only a bad moment: once more, now that nothing is left.
    else void start(live ? 0 : old.at + v.currentTime)
  }, [live, request, start])

  useEffect(() => {
    void start(wanted.at)
    const leave = () => { if (current.current) stop(current.current) }
    window.addEventListener('pagehide', leave)
    return () => {
      latest.current++
      window.removeEventListener('pagehide', leave)
      leave()
    }
  }, []) // eslint-disable-line -- a Screen is made for one thing to play

  const position = useCallback(() => (playing?.at ?? 0) + (video.current?.currentTime ?? 0), [playing])

  useEffect(() => {
    const v = video.current
    if (!playing || !v) return
    const mine = latest.current
    moving.current = false
    const hls = new Hls({ startPosition: live ? -1 : 0, liveSyncDurationCount: 2, backBufferLength: 120, maxBufferLength: 60, ...(!live && { pLoader: EagerLoader as unknown as HlsConfig['pLoader'] }) })
    const repair = (picture: boolean) => {
      if (mine !== latest.current) return
      // Browsers give up on a broken hardware decoder after three failures.
      if (attempts.current++ >= 5) setTrouble({ reason: picture ? 'unsupported' : 'unreachable' })
      // The received video is still good for a new decoder, once.
      else if (picture && attempts.current === 1) hls.recoverMediaError()
      else {
        // The decoder can also break by itself, whatever it is given.
        if (!picture || attempts.current > 3) avoid.current.push(playing.version)
        if (picture) void start(live ? 0 : playing.at + v.currentTime)
        else void replace(playing)
      }
    }
    hls.on(Hls.Events.ERROR, (_, e) => {
      // "Not found" is the server saying that the stream failed. hls.js would
      // ask twice more, which takes three seconds.
      const over = e.details === Hls.ErrorDetails.LEVEL_LOAD_ERROR && e.response?.code === 404
      if (e.fatal || over) repair(e.type === Hls.ErrorTypes.MEDIA_ERROR)
    })
    // hls.js says nothing when the browser's decoder gives up.
    const failed = () => { if (v.error?.code === MediaError.MEDIA_ERR_DECODE) repair(true) }
    v.addEventListener('error', failed)
    // Some browsers only start after a press.
    const begin = () => { if (!held.current) v.play().catch(() => { setPaused(true); setWaiting(false) }) }
    v.addEventListener('loadeddata', begin)
    hls.loadSource(playing.address)
    hls.attachMedia(v)
    const look = () => {
      if (moving.current) return
      setTime(playing.at + v.currentTime)
      if (live) setBehind(Math.max(0, (hls.liveSyncPosition ?? v.currentTime) - v.currentTime))
    }
    v.addEventListener('timeupdate', look)
    const calm = setInterval(() => { if (!v.paused) attempts.current = 0 }, 60_000)
    return () => {
      clearInterval(calm)
      v.removeEventListener('error', failed)
      v.removeEventListener('loadeddata', begin)
      v.removeEventListener('timeupdate', look)
      hls.destroy()
    }
  }, [playing, live, start, replace])

  // Remember how far this person got: regularly, and when leaving.
  useEffect(() => {
    const duration = playing?.duration
    if (!playing || !duration) return
    let saved = -1
    const save = () => {
      const at = Math.floor(position())
      if (at === saved || at < 15) return
      saved = at
      void fetch('/api/progress', {
        method: 'PUT', keepalive: true, headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ profile: profile.id, title: id, version: playing.version, season: wanted.season ?? 0, number: wanted.number ?? 0, position: Math.min(at, duration), duration }),
      }).then(personalChanged, () => {})
    }
    const every = setInterval(save, 10_000)
    const v = video.current!
    v.addEventListener('pause', save)
    return () => {
      clearInterval(every)
      v.removeEventListener('pause', save)
      save()
    }
  }, [playing, position, id, profile.id, wanted.season, wanted.number])

  const duration = playing?.duration ?? 0
  const seek = useCallback((to: number) => {
    const v = video.current
    if (!v || !playing) return
    if (live) {
      if (v.seekable.length > 0) v.currentTime = Math.min(v.seekable.end(0) - 2, Math.max(v.seekable.start(0) + 1, to))
      return
    }
    const target = Math.min(Math.max(0, to), Math.max(0, duration - 3))
    const inside = target - playing.at
    // Already received, or the server has to start from there.
    if (v.seekable.length > 0 && inside >= 0 && inside <= v.seekable.end(0)) {
      v.currentTime = inside
      setTime(target)
      setEnded(false)
    } else void start(target, playing.audio_playing ?? undefined)
  }, [playing, live, duration, start])

  const toggle = useCallback(() => {
    const v = video.current
    held.current = !v?.paused
    if (v?.paused) void v.play().catch(() => {})
    else v?.pause()
  }, [])
  const toLive = () => { const v = video.current; if (v && v.seekable.length > 0) { v.currentTime = v.seekable.end(0) - 4; void v.play() } }

  const leave = useCallback(() => {
    if (history.state?.idx > 0) go(-1)
    else go(live ? '/live' : `/title/${encodeURIComponent(id)}`, { replace: true })
  }, [go, id, live])

  // Neighbours: the next episode, or the channels before and after.
  const episodes = useQuery({ ...queries.episodes(profile.id, id), enabled: id.startsWith('series:') })
  const index = episodes.data?.findIndex((e) => e.season === wanted.season && e.number === wanted.number) ?? -1
  const episode = episodes.data?.[index]
  const following = index >= 0 ? episodes.data?.[index + 1] : undefined
  const channels = useQuery({ ...queries.channels(profile.id, page.data?.title.market ?? profile.market, page.data?.title.event ?? false), enabled: live && !!page.data })
  const channel = channels.data?.find((c) => c.title.id === id)
  const beside = useMemo(() => {
    const same = channels.data?.filter((c) => c.topic === channel?.topic) ?? []
    const at = same.findIndex((c) => c.title.id === id)
    return at < 0 || same.length < 2 ? undefined : { down: same.at(at - 1)!.title.id, up: same[(at + 1) % same.length]!.title.id }
  }, [channels.data, channel?.topic, id])
  const zap = useCallback((to: string | undefined) => { if (to) go(playPath(to), { replace: true }) }, [go])

  // The buttons leave when nobody touches anything.
  const [awake, setAwake] = useState(true)
  const sleep = useRef<ReturnType<typeof setTimeout>>(undefined)
  const wake = useCallback(() => {
    setAwake(true)
    clearTimeout(sleep.current)
    sleep.current = setTimeout(() => setAwake(false), 4000)
  }, [])
  useEffect(() => { wake(); return () => clearTimeout(sleep.current) }, [wake])
  const shown = awake || paused || !!trouble || waiting || menu || ended

  const [full, setFull] = useState(false)
  useEffect(() => {
    const look = () => setFull(!!document.fullscreenElement)
    document.addEventListener('fullscreenchange', look)
    return () => document.removeEventListener('fullscreenchange', look)
  }, [])
  const fullscreen = useCallback(() => {
    const v = video.current as (HTMLVideoElement & { webkitEnterFullscreen?: () => void }) | null
    if (document.fullscreenElement) void document.exitFullscreen()
    else if (frame.current?.requestFullscreen) void frame.current.requestFullscreen()
    else v?.webkitEnterFullscreen?.()
  }, [])

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (menu || e.ctrlKey || e.metaKey || e.altKey) return
      const onControl = e.target instanceof Element && e.target.closest('button, a')
      const actions: Record<string, () => void> = {
        ' ': toggle, k: toggle, f: fullscreen, m: () => { if (video.current) video.current.muted = !video.current.muted },
        ArrowLeft: () => seek((live ? video.current!.currentTime : position()) - 10), ArrowRight: () => seek((live ? video.current!.currentTime : position()) + 10),
        ArrowUp: () => zap(beside?.up), ArrowDown: () => zap(beside?.down), Escape: leave,
      }
      wake()
      const action = actions[e.key]
      if (!action || (onControl && e.key === ' ')) return
      e.preventDefault()
      action()
    }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  }, [menu, toggle, fullscreen, seek, position, zap, beside, leave, wake, live])

  const title = page.data?.title.name ?? ''
  const nextEpisode = () => following && go(playPath(id, following), { replace: true })
  const credits = !!following && duration > 0 && duration - time < 40
  const chosenSubtitles = subtitles === undefined ? (playing?.subtitles_suggested ?? null) : subtitles

  return (
    <div className="player" ref={frame} data-shown={shown} onPointerMove={wake} onPointerDown={wake}>
      <video
        ref={video}
        playsInline
        onClick={() => { if (matchMedia('(hover: hover)').matches) toggle(); else if (shown && awake) setAwake(false) }}
        onPlay={() => setPaused(false)}
        onPause={() => setPaused(true)}
        onWaiting={() => setWaiting(true)}
        onPlaying={() => setWaiting(false)}
        onCanPlay={() => setWaiting(false)}
        onVolumeChange={(e) => setMuted(e.currentTarget.muted)}
        onEnded={() => { setEnded(true); if (following) nextEpisode() }}
      />
      {playing && chosenSubtitles !== null && <Subtitles key={`${playing.id} ${chosenSubtitles}`} video={video} from={playing.at} address={playing.address.replace('index.m3u8', `subtitles-${chosenSubtitles}.vtt`)} raised={shown} />}

      <AnimatePresence>{waiting && !trouble && <motion.div className="player-wait" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ delay: 0.25 }} role="status"><span className="ring" /><span>{t.loading}</span></motion.div>}</AnimatePresence>

      {trouble && <Sorry trouble={trouble} t={t} retry={() => { attempts.current = 0; void start(time) }} leave={leave} />}

      <div className="player-top">
        <button className="button clear" onClick={leave}><ArrowLeft />{t.back}</button>
        <div className="player-title">
          <span>{title}</span>
          {episode && <span className="quiet">{t.season(episode.season)}, {t.episode(episode.number).toLocaleLowerCase()}{episode.name && ` : ${episode.name}`}</span>}
          {channel?.now && <span className="quiet">{channel.now.title}</span>}
        </div>
      </div>

      {!trouble && (
        <>
          <div className="player-middle">
            <button className="button clear round jump" onClick={() => seek((live ? video.current!.currentTime : position()) - 10)} aria-label={t.backTen} title={t.backTen}><RotateCcw /><span>10</span></button>
            <button className="button clear round big" onClick={toggle} aria-label={paused ? t.play : t.pause}>{paused ? <Play fill="currentColor" /> : <Pause fill="currentColor" />}</button>
            <button className="button clear round jump" onClick={() => seek((live ? video.current!.currentTime : position()) + 10)} aria-label={t.forwardTen} title={t.forwardTen} disabled={live && behind < 8}><RotateCw /><span>10</span></button>
          </div>
          <div className="player-bottom">
            {live ? (
              <div className="player-line">
                {channel?.now && <><span className="numbers">{t.time(channel.now.start)}</span><OnAir now={channel.now} /><span className="numbers">{t.time(channel.now.stop)}</span></>}
              </div>
            ) : (
              <Timeline time={time} duration={duration} seek={seek} label={t.position} />
            )}
            <div className="player-buttons">
              {live && (behind > 12
                ? <button className="button main" onClick={toLive}><CirclePlay />{t.toLive}</button>
                : <span className="is-live">{t.isLive}</span>)}
              {beside && (
                <div className="zapper" role="group" aria-label={t.channel}>
                  <button className="button plain round" onClick={() => zap(beside.down)} aria-label={t.channelDown} title={t.channelDown}><ChevronDown /></button>
                  <span aria-hidden="true">{t.channel}</span>
                  <button className="button plain round" onClick={() => zap(beside.up)} aria-label={t.channelUp} title={t.channelUp}><ChevronUp /></button>
                </div>
              )}
              {following && <button className={`button ${credits ? 'main' : 'clear'}`} onClick={nextEpisode}><SkipForward />{t.nextEpisode}</button>}
              <span className="space" />
              {playing && (playing.audio.length > 1 || playing.subtitles.length > 0) && <button className="button clear" onClick={() => setMenu(true)}><Captions /><span className="wide-only">{t.soundAndSubtitles}</span></button>}
              <button className="button clear round" onClick={() => { video.current!.muted = !muted }} aria-label={muted ? t.unmute : t.mute} title={muted ? t.unmute : t.mute}>{muted ? <VolumeX /> : <Volume2 />}</button>
              <button className="button clear round" onClick={fullscreen} aria-label={full ? t.leaveFullscreen : t.fullscreen} title={full ? t.leaveFullscreen : t.fullscreen}>{full ? <Minimize /> : <Maximize />}</button>
            </div>
          </div>
        </>
      )}

      {menu && playing && (
        <Sheet title={t.soundAndSubtitles} close={() => setMenu(false)}>
          <Tracks name={t.sound} t={t} tracks={playing.audio} chosen={playing.audio_playing ?? null} choose={(index) => { if (index !== null && index !== playing.audio_playing) void start(position(), index) }} />
          {playing.subtitles.length > 0 && <Tracks name={t.subtitles} none={t.none} t={t} tracks={playing.subtitles} chosen={chosenSubtitles} choose={setSubtitles} />}
        </Sheet>
      )}
    </div>
  )
}

function Timeline({ time, duration, seek, label }: { time: number; duration: number; seek: (to: number) => void; label: string }) {
  // While held, the line follows the finger and not the film.
  const [held, setHeld] = useState<number>()
  const release = () => { if (held !== undefined) { seek(held); setHeld(undefined) } }
  const at = held ?? time
  return (
    <div className="player-line">
      <span className="numbers">{clock(at)}</span>
      <input
        type="range" className="timeline" aria-label={label} aria-valuetext={clock(at)} min={0} max={Math.max(1, duration)} step={1} value={at}
        style={{ '--share': `${duration ? (at / duration) * 100 : 0}%` }}
        onChange={(e) => setHeld(Number(e.target.value))} onPointerUp={release} onKeyUp={release} onBlur={release}
      />
      <span className="numbers">{clock(duration)}</span>
    </div>
  )
}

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
    return { index: track.index as number | null, text: before ? `${names[i]} ${before + 1}` : names[i] }
  })
}

function Tracks({ name, none, tracks, chosen, choose, t }: { name: string; none?: string; tracks: Track[]; chosen: number | null; choose: (index: number | null) => void; t: Speech }) {
  const all = [...(none ? [{ index: null, text: none }] : []), ...named(tracks, t)]
  return (
    <fieldset className="tracks">
      <legend>{name}</legend>
      <ul className="options">
        {all.map((x) => (
          <li key={x.index}>
            <button className="option" aria-pressed={x.index === chosen} onClick={() => choose(x.index)}>
              <span>{x.text}</span>
              {x.index === chosen && <Check aria-hidden="true" />}
            </button>
          </li>
        ))}
      </ul>
    </fieldset>
  )
}

/** Our own subtitles, so that they are large and look the same everywhere. */
function Subtitles({ video, address, from, raised }: { video: React.RefObject<HTMLVideoElement | null>; address: string; from: number; raised: boolean }) {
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
      const now = from + (video.current?.currentTime ?? 0)
      setText(cues.filter((c) => c.start <= now && now < c.end).map((c) => c.text).join('\n'))
    }, 100)
    return () => clearInterval(every)
  }, [cues, video, from])
  return text ? <p className="player-subtitles" data-raised={raised}><span>{text}</span></p> : null
}

function Sorry({ trouble, t, retry, leave }: { trouble: Trouble; t: Speech; retry: () => void; leave: () => void }) {
  const people = trouble.reason === 'busy' ? new Intl.ListFormat(t.language).format(trouble.watching) : ''
  const [icon, title, hint]: [ReactNode, string, string] = {
    busy: [<MonitorPlay key="" />, t.busy, t.busyBy(people)] as [ReactNode, string, string],
    unreachable: [<TriangleAlert key="" />, t.unreachable, t.unreachableHint] as [ReactNode, string, string],
    unsupported: [<TriangleAlert key="" />, t.unsupported, t.unsupportedHint] as [ReactNode, string, string],
    'not-playable': [<TriangleAlert key="" />, t.notPlayable, t.notPlayableHint] as [ReactNode, string, string],
    replaced: [<TriangleAlert key="" />, t.wrong, t.wrongHint] as [ReactNode, string, string],
    wrong: [<TriangleAlert key="" />, t.wrong, t.wrongHint] as [ReactNode, string, string],
  }[trouble.reason]
  return (
    <div className="message player-sorry" role="alert">
      {icon}
      <h2>{title}</h2>
      <p className="quiet">{hint}</p>
      <div className="actions">
        {trouble.reason === 'not-playable'
          ? <Link to="/settings" className="button main">{t.addSubscription}</Link>
          : <button className="button main" onClick={retry}>{t.retry}</button>}
        <button className="button clear" onClick={leave}>{t.back}</button>
      </div>
    </div>
  )
}
