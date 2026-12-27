import { useQuery } from '@tanstack/react-query'
import { ArrowLeft, CalendarDays, Captions, ChevronDown, ChevronUp, CirclePlay, Maximize, Minimize, MonitorPlay, Pause, Play, RotateCcw, RotateCw, SkipBack, SkipForward, TriangleAlert, Volume2, VolumeX } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { api, personalChanged, queries, type Programme, type Track } from '../api'
import type { Speech } from '../i18n'
import { useMe, useSpeech } from '../me'
import { channelPath, playPath, QUALITY, sized } from '../parts'
import { QualitySheet, SoundSheet } from './choices'
import { Playback, present, type Trouble, type Wanted } from './playback'
import { Subtitles } from './subtitles'
import { Timeline } from './timeline'

const clock = (seconds: number) => {
  const s = Math.max(0, Math.floor(seconds))
  const two = (n: number) => String(n).padStart(2, '0')
  return s < 3600 ? `${Math.floor(s / 60)}:${two(s % 60)}` : `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`
}

export function Player() {
  const { id = '' } = useParams()
  const [query] = useSearchParams()
  const { profile } = useMe()
  const number = (name: string) => (query.has(name) ? Number(query.get(name)) : undefined)
  const wanted: Wanted = { profile: profile.id, title: id, season: number('season'), number: number('number'), version: number('version'), at: number('at') }
  return <Screen key={`${id} ${query}`} wanted={wanted} />
}

function Screen({ wanted }: { wanted: Wanted }) {
  const t = useSpeech()
  const go = useNavigate()
  const id = wanted.title
  const [playback] = useState(() => new Playback(id.startsWith('live:'), wanted))
  const { playing, trouble, waiting, paused, muted, ended, time, live } = useSyncExternalStore(playback.subscribe, playback.get)
  const page = useQuery(queries.title(wanted.profile, id))
  const title = page.data?.title
  const channel = useChannel(playback, time, live)
  const episodes = useEpisodes(wanted)
  useProgress(playback)

  const [menu, setMenu] = useState<'sound' | 'quality'>()
  const [awake, wake, sleep] = useAwake()
  const shown = awake || paused || !!trouble || waiting || !!menu || ended
  const frame = useRef<HTMLDivElement>(null)
  const [full, fullscreen] = useFullscreen(frame)

  const leave = useCallback(() => {
    if (history.state?.idx > 0) go(-1)
    else go(!playback.channel ? `/title/${encodeURIComponent(id)}` : wanted.at ? channelPath(id) : '/live', { replace: true })
  }, [go, id, playback, wanted.at])
  const instead = useCallback((path: string | undefined) => { if (path) go(path, { replace: true }) }, [go])
  const { up, down } = channel
  const { next } = episodes
  useEffect(() => { if (ended) instead(next) }, [ended, next, instead])

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (menu || e.ctrlKey || e.metaKey || e.altKey) return
      const actions: Record<string, () => void> = {
        ' ': playback.toggle, k: playback.toggle, f: fullscreen, m: playback.mute, Escape: leave,
        ArrowLeft: () => playback.seek(playback.position() - 10), ArrowRight: () => playback.seek(playback.position() + 10),
        ArrowUp: () => instead(up), ArrowDown: () => instead(down),
      }
      wake()
      const action = actions[e.key]
      if (!action || (e.key === ' ' && e.target instanceof Element && e.target.closest('button, a'))) return
      e.preventDefault()
      action()
    }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  }, [menu, playback, fullscreen, instead, up, down, leave, wake])

  // Nothing chosen: what the server suggests.
  const [wish, setWish] = useState<Track | null>()
  const subtitles = playing ? alike(playing.subtitles, wish, playing.subtitles_suggested ?? null) : null

  const duration = playing?.duration ?? 0
  const behind = live ? Math.max(0, channel.now - time) : Infinity
  const heading = playback.channel
    ? { name: (!live && channel.programme?.title) || title?.name, more: live ? channel.programme?.title : [channel.programme && title?.name, channel.day].filter(Boolean).join(', ') }
    : { name: title?.name, more: episodes.name }

  useMediaKeys(playback, heading.name, heading.more, sized(title?.image, 'w500'), () => instead(playback.channel ? up : next), up ? () => instead(down) : undefined)

  return (
    <div className="player" ref={frame} data-shown={shown} onPointerMove={wake} onPointerDown={wake}>
      <video ref={playback.attach} playsInline onClick={() => { if (matchMedia('(hover: hover)').matches) playback.toggle(); else if (shown && awake) sleep() }} />
      {playing && subtitles !== null && <Subtitles key={`${playing.id} ${subtitles}`} position={playback.position} address={playing.address.replace('index.m3u8', `subtitles-${subtitles}.vtt`)} raised={shown} />}

      <AnimatePresence>{waiting && !trouble && <motion.div className="player-wait" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ delay: 0.25 }} role="status"><span className="ring" /><span>{t.loading}</span></motion.div>}</AnimatePresence>

      {trouble && <Sorry trouble={trouble} t={t} retry={playback.retry} toLive={playback.channel && !live ? playback.toLive : undefined} leave={leave} />}

      <div className="player-top">
        <button className="button clear" onClick={leave}><ArrowLeft />{t.back}</button>
        <div className="player-title">
          <span>{heading.name}</span>
          {heading.more && <span className="quiet">{heading.more}</span>}
        </div>
      </div>

      {!trouble && (
        <>
          <div className="player-middle">
            <button className="button clear round jump" onClick={() => playback.seek(playback.position() - 10)} aria-label={t.backTen} title={t.backTen}><RotateCcw /><span>10</span></button>
            <button className="button clear round big" onClick={playback.toggle} aria-label={paused ? t.play : t.pause}>{paused ? <Play fill="currentColor" /> : <Pause fill="currentColor" />}</button>
            <button className="button clear round jump" onClick={() => playback.seek(playback.position() + 10)} aria-label={t.forwardTen} title={t.forwardTen} disabled={behind < 8}><RotateCw /><span>10</span></button>
          </div>
          <div className="player-bottom">
            {playback.channel
              ? <Timeline time={time} from={channel.from} to={channel.to} limit={channel.now} seek={playback.seek} label={t.position} say={t.time} ends={[t.time(channel.from), t.time(channel.to)]} />
              : <Timeline time={time} from={0} to={duration} limit={duration} seek={playback.seek} label={t.position} say={clock} ends={[undefined, clock(duration)]} />}
            <div className="player-buttons">
              {playback.channel && (behind > 12
                ? <button className="button clear" onClick={playback.toLive}><CirclePlay />{t.toLive}</button>
                : <span className="is-live">{t.isLive}</span>)}
              {up && live && (
                <div className="zapper" role="group" aria-label={t.channel}>
                  <button className="button plain round" onClick={() => instead(down)} aria-label={t.channelDown} title={t.channelDown}><ChevronDown /></button>
                  <span aria-hidden="true">{t.channel}</span>
                  <button className="button plain round" onClick={() => instead(up)} aria-label={t.channelUp} title={t.channelUp}><ChevronUp /></button>
                </div>
              )}
              {channel.restart && <button className="button clear" onClick={channel.restart} aria-label={t.fromStart} title={t.fromStart}><SkipBack /><span className="wide-only">{t.fromStart}</span></button>}
              {next && <button className={`button ${duration > 0 && duration - time < 40 ? 'main' : 'clear'}`} onClick={() => instead(next)}><SkipForward />{t.nextEpisode}</button>}
              <span className="space" />
              {playback.channel && title?.guide && <Link to={channelPath(id)} className="button clear" aria-label={t.programmes} title={t.programmes}><CalendarDays /><span className="wide-only">{t.programmes}</span></Link>}
              {playing && playing.qualities.length > 1 && <button className="button clear" onClick={() => setMenu('quality')} aria-label={`${t.quality}: ${QUALITY[playing.quality]}`} title={t.quality}>{QUALITY[playing.quality]}</button>}
              {playing && (playing.audio.length > 1 || playing.subtitles.length > 0) && <button className="button clear" onClick={() => setMenu('sound')} aria-label={t.soundAndSubtitles} title={t.soundAndSubtitles}><Captions /><span className="wide-only">{t.soundAndSubtitles}</span></button>}
              <button className="button clear round" onClick={playback.mute} aria-label={muted ? t.unmute : t.mute} title={muted ? t.unmute : t.mute}>{muted ? <VolumeX /> : <Volume2 />}</button>
              <button className="button clear round" onClick={fullscreen} aria-label={full ? t.leaveFullscreen : t.fullscreen} title={full ? t.leaveFullscreen : t.fullscreen}>{full ? <Minimize /> : <Maximize />}</button>
            </div>
          </div>
        </>
      )}

      {menu === 'quality' && playing && <QualitySheet playing={playing} playback={playback} close={() => setMenu(undefined)} />}
      {menu === 'sound' && playing && <SoundSheet playing={playing} playback={playback} subtitles={subtitles} chooseSubtitles={setWish} close={() => setMenu(undefined)} />}
    </div>
  )
}

/** The track most like the one a person chose, perhaps in another version. */
function alike(tracks: Track[], wish: Track | null | undefined, suggested: number | null) {
  if (!wish) return wish === null ? null : suggested
  const same = tracks.filter((track) => track.language === wish.language && track.purpose === wish.purpose)
  return (same.find((track) => track.market === wish.market) ?? same[0])?.index ?? null
}

const twoHours = 7200

/** What is around a moment of a channel: the programme, its neighbours. */
function useChannel(playback: Playback, time: number, live: boolean) {
  const t = useSpeech()
  const { profile } = useMe()
  const id = playback.wanted.title
  const [now, setNow] = useState(present)
  useEffect(() => {
    if (!playback.channel) return
    const every = setInterval(() => setNow(present()), 1000)
    return () => clearInterval(every)
  }, [playback])

  const title = useQuery(queries.title(profile.id, id)).data?.title
  const channels = useQuery({ ...queries.channels(profile.id, title?.market ?? profile.market, title?.event ?? false), enabled: playback.channel && !!title })
  const channel = channels.data?.find((c) => c.title.id === id)
  playback.kept = channel?.replay_days ?? 0
  const onAir = [channel?.now, channel?.next].filter((p) => p != null)
  // The whole guide is only needed to go back.
  const schedule = useQuery({ ...queries.schedule(profile.id, id), enabled: !!channel?.title.guide && (!live || !onAir.some((p) => p.start <= time)) })
  const programmes: Programme[] = schedule.data?.programmes ?? onAir
  const programme = playback.channel ? programmes.find((p) => p.start <= time && time < p.stop) : undefined

  const beside = useMemo(() => {
    const same = channels.data?.filter((c) => c.topic === channel?.topic) ?? []
    const at = same.findIndex((c) => c.title.id === id)
    return at < 0 || same.length < 2 ? {} : { down: playPath(same.at(at - 1)!.title.id), up: playPath(same[(at + 1) % same.length]!.title.id) }
  }, [channels.data, channel?.topic, id])

  // Without a guide: the last two hours, or what is around that moment.
  const from = programme?.start ?? (now - time < twoHours ? now - twoHours : time - twoHours / 2)
  return {
    ...beside, now, programme, from, to: programme?.stop ?? from + twoHours,
    day: t.day(new Date(time * 1000).setHours(0, 0, 0, 0) / 1000).toLocaleLowerCase(t.language),
    /** To the start of the programme, or of the one before for who is there already. */
    restart: playback.kept > 0 ? () => {
      const before = programmes.findLast((p) => p.start < from)
      playback.seek((time - from > 15 ? from : (before?.start ?? from - twoHours / 4)) + 1)
    } : undefined,
  }
}

function useEpisodes({ profile, title, season, number }: Wanted) {
  const t = useSpeech()
  const { data } = useQuery({ ...queries.episodes(profile, title), enabled: title.startsWith('series:') })
  const index = data?.findIndex((e) => e.season === season && e.number === number) ?? -1
  const episode = data?.[index]
  const following = index >= 0 ? data?.[index + 1] : undefined
  return {
    name: episode && `${t.season(episode.season)}, ${t.episode(episode.number).toLocaleLowerCase()}${episode.name ? ` : ${episode.name}` : ''}`,
    next: following && playPath(title, following),
  }
}

/** Remembers how far this person got: regularly, and when leaving. Who goes back
    to live is done with the past. */
function useProgress(playback: Playback) {
  const { playing, live } = useSyncExternalStore(playback.subscribe, playback.get)
  const past = useRef(false)
  useEffect(() => {
    const { profile, title, season, number } = playback.wanted
    if (live && past.current) {
      past.current = false
      void api.DELETE('/api/progress', { params: { query: { profile, id: title } } }).then(personalChanged, () => {})
    }
    const duration = playing?.duration ?? 0
    if (live || !playing || (!duration && !playback.channel)) return
    past.current = playback.channel
    let saved = -1
    const save = () => {
      const at = Math.floor(playback.position())
      if (at === saved || at < 15 || playback.get().live) return
      saved = at
      void fetch('/api/progress', {
        method: 'PUT', keepalive: true, headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ profile, title, version: playing.version, season: season ?? 0, number: number ?? 0, position: duration ? Math.min(at, duration) : at, duration }),
      }).then(personalChanged, () => {})
    }
    const every = setInterval(save, 10_000)
    return () => { clearInterval(every); save() }
  }, [playback, playing, live])
}

/** The keys of a keyboard, headphones or a locked phone, and what they show. */
function useMediaKeys(playback: Playback, title: string | undefined, artist: string | undefined, picture: string | undefined, next: () => void, previous: (() => void) | undefined) {
  const { playing, paused } = useSyncExternalStore(playback.subscribe, playback.get)
  const go = useRef({ next, previous })
  useEffect(() => { go.current = { next, previous } })
  const hasPrevious = !!previous
  useEffect(() => {
    const session = navigator.mediaSession
    if (!session || !playing) return
    session.metadata = new MediaMetadata({ title, artist, artwork: picture ? [{ src: picture }] : [] })
    const keys: [MediaSessionAction, MediaSessionActionHandler | null][] = [
      ['play', playback.toggle], ['pause', playback.toggle],
      ['seekbackward', (e) => playback.seek(playback.position() - (e.seekOffset ?? 10))],
      ['seekforward', (e) => playback.seek(playback.position() + (e.seekOffset ?? 10))],
      ['nexttrack', () => go.current.next()],
      ['previoustrack', hasPrevious ? () => go.current.previous?.() : null],
    ]
    for (const [key, act] of keys) session.setActionHandler(key, act)
    return () => {
      for (const [key] of keys) session.setActionHandler(key, null)
      session.metadata = null
    }
  }, [playback, playing, title, artist, picture, hasPrevious])
  useEffect(() => { if (navigator.mediaSession) navigator.mediaSession.playbackState = paused ? 'paused' : 'playing' }, [paused])
}

/** The buttons leave when nobody touches anything. */
function useAwake() {
  const [awake, setAwake] = useState(true)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const wake = useCallback(() => {
    setAwake(true)
    clearTimeout(timer.current)
    timer.current = setTimeout(() => setAwake(false), 4000)
  }, [])
  useEffect(() => { wake(); return () => clearTimeout(timer.current) }, [wake])
  return [awake, wake, useCallback(() => setAwake(false), [])] as const
}

function useFullscreen(frame: React.RefObject<HTMLElement | null>) {
  const [full, setFull] = useState(false)
  useEffect(() => {
    const look = () => setFull(!!document.fullscreenElement)
    document.addEventListener('fullscreenchange', look)
    return () => document.removeEventListener('fullscreenchange', look)
  }, [])
  const change = useCallback(() => {
    // iPhones only show the video itself in full screen.
    const video = frame.current?.querySelector('video') as (HTMLVideoElement & { webkitEnterFullscreen?: () => void }) | null | undefined
    if (document.fullscreenElement) void document.exitFullscreen()
    else if (frame.current?.requestFullscreen) void frame.current.requestFullscreen()
    else video?.webkitEnterFullscreen?.()
  }, [frame])
  return [full, change] as const
}

function Sorry({ trouble, t, retry, toLive, leave }: { trouble: Trouble; t: Speech; retry: () => void; toLive?: () => void; leave: () => void }) {
  const people = trouble.reason === 'busy' ? new Intl.ListFormat(t.language).format(trouble.watching) : ''
  const [icon, title, hint]: [ReactNode, string, string] = {
    busy: [<MonitorPlay key="" />, t.busy, t.busyBy(people)] as [ReactNode, string, string],
    unreachable: [<TriangleAlert key="" />, t.unreachable, t.unreachableHint] as [ReactNode, string, string],
    unsupported: [<TriangleAlert key="" />, t.unsupported, t.unsupportedHint] as [ReactNode, string, string],
    'not-playable': [<TriangleAlert key="" />, t.notPlayable, t.notPlayableHint] as [ReactNode, string, string],
    'no-replay': [<TriangleAlert key="" />, t.noReplay, t.noReplayHint] as [ReactNode, string, string],
    replaced: [<TriangleAlert key="" />, t.wrong, t.wrongHint] as [ReactNode, string, string],
    wrong: [<TriangleAlert key="" />, t.wrong, t.wrongHint] as [ReactNode, string, string],
  }[trouble.reason]
  return (
    <div className="message player-sorry" role="alert">
      {icon}
      <h2>{title}</h2>
      <p className="quiet">{hint}</p>
      <div className="actions">
        {toLive && <button className="button main" onClick={toLive}>{t.toLive}</button>}
        {trouble.reason === 'not-playable'
          ? <Link to="/settings" className="button main">{t.addSubscription}</Link>
          : <button className={`button ${toLive ? 'clear' : 'main'}`} onClick={retry}>{t.retry}</button>}
        <button className="button clear" onClick={leave}>{t.back}</button>
      </div>
    </div>
  )
}
