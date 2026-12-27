import { useQuery } from '@tanstack/react-query'
import { ArrowLeft, CalendarDays, Captions, ChevronDown, ChevronUp, CirclePlay, Maximize, Minimize, MonitorPlay, Pause, Play, RotateCcw, RotateCw, SkipBack, SkipForward, SlidersHorizontal, TriangleAlert, Volume2, VolumeX } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { personalChanged, queries, type Programme, type Track } from '../api'
import type { Speech } from '../i18n'
import { useMe, useSpeech } from '../me'
import { channelPath, playPath, QUALITY, sized } from '../parts'
import { Broadcast } from './broadcast'
import { QualitySheet, SoundSheet } from './choices'
import { Playback, type Trouble, type Wanted } from './playback'
import { useFullscreen, useShape } from './shape'
import { Subtitles } from './subtitles'
import { clock, late } from './times'
import { Timeline } from './timeline'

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
  const { playing, trouble, missed, waiting, paused, muted, ended, time, live } = useSyncExternalStore(playback.subscribe, playback.get)
  const page = useQuery(queries.title(wanted.profile, id))
  const title = page.data?.title
  const channel = useChannel(playback, time)
  const episodes = useEpisodes(wanted)
  useProgress(playback)

  const [menu, setMenu] = useState<'sound' | 'quality'>()
  const [awake, wake, sleep] = useAwake()
  const frame = useRef<HTMLDivElement>(null)
  const shape = useShape(frame)
  const { full, change: fullscreen, possible: canFill } = useFullscreen(frame)
  const shown = shape === 'tall' || awake || paused || !!trouble || waiting || !!menu || ended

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
        ArrowLeft: () => playback.jump(e.shiftKey ? -60 : -10), ArrowRight: () => playback.jump(e.shiftKey ? 60 : 10),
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
  const isLive = playback.isLive(time)
  const heading = playback.channel
    ? { name: channel.programme?.title || title?.name, more: channel.programme && title?.name }
    : { name: title?.name, more: episodes.name }

  useMediaKeys(playback, heading.name, heading.more, sized(title?.image, 'w500'), () => instead(playback.channel ? up : next), up ? () => instead(down) : undefined)

  const name = (
    <div className="player-title">
      <span>{heading.name}</span>
      {heading.more && <span className="quiet">{heading.more}</span>}
    </div>
  )
  const back = shape === 'wide'
    ? <button className="button clear" onClick={leave}><ArrowLeft />{t.back}</button>
    : <button className="button clear round" onClick={leave} aria-label={t.back}><ArrowLeft /></button>
  const sorry = trouble && <Sorry trouble={trouble} t={t} retry={playback.retry} toLive={playback.channel && !live ? playback.toLive : undefined} />

  const line = playback.channel
    ? <Broadcast time={time} now={channel.now} oldest={playback.oldest()} programmes={channel.programmes} live={isLive} seek={playback.seek} toLive={playback.toLive} />
    : <Timeline time={time} duration={duration} seek={playback.seek} label={t.position} />
  const moment = playback.channel && (
    <p className="player-moment numbers">
      <strong>{t.moment(time)}</strong>
      {!isLive && <span aria-label={t.late(clock(channel.now - time))}>{late(channel.now - time)}</span>}
      {isLive && shape !== 'wide' && <span>{t.isLive}</span>}
      {missed && isLive && <span role="status">{t.noReplay}</span>}
    </p>
  )
  const toLive = playback.channel && !isLive && <button className="button clear" onClick={playback.toLive}><CirclePlay />{t.toLive}</button>
  const zapper = up && isLive && (
    <div className="zapper" role="group" aria-label={t.channel}>
      <button className="button plain round" onClick={() => instead(down)} aria-label={t.channelDown} title={t.channelDown}><ChevronDown /></button>
      <span aria-hidden="true">{t.channel}</span>
      <button className="button plain round" onClick={() => instead(up)} aria-label={t.channelUp} title={t.channelUp}><ChevronUp /></button>
    </div>
  )
  const nearEnd = duration > 0 && duration - time < 40
  const nextEpisode = next && (shape === 'wide' || nearEnd) && <button className={`button ${nearEnd ? 'main' : 'clear'}`} onClick={() => instead(next)}><SkipForward />{t.nextEpisode}</button>

  // To the programme or the episode beside this one: with the other moves on a
  // phone, in words where there is room.
  const again = channel.restart ?? (next ? () => playback.seek(0) : undefined)
  const onward = channel.following ?? (next ? () => instead(next) : undefined)
  const onwardName = playback.channel ? t.nextProgramme : t.nextEpisode
  const beside = shape !== 'wide' && (playback.channel || !!next)
  const moves = (
    <div className="player-moves">
      {beside && <button className="button clear round" onClick={again} disabled={!again} aria-label={t.fromStart}><SkipBack /></button>}
      <button className="button clear round jump" onClick={() => playback.jump(-10)} aria-label={t.backTen} title={t.backTen}><RotateCcw /><span>10</span></button>
      <button className="button clear round big" onClick={playback.toggle} aria-label={paused ? t.play : t.pause}>{paused ? <Play fill="currentColor" /> : <Pause fill="currentColor" />}</button>
      <button className="button clear round jump" onClick={() => playback.jump(10)} aria-label={t.forwardTen} title={t.forwardTen} disabled={isLive}><RotateCw /><span>10</span></button>
      {beside && <button className="button clear round" onClick={onward} disabled={!onward} aria-label={onwardName}><SkipForward /></button>}
    </div>
  )

  const look = shape === 'tall' ? 'tile' : 'button clear'
  const quality = playing && QUALITY[playing.quality]
  const choices = (
    <>
      {playback.channel && title?.guide && <Link to={channelPath(id)} className={look} aria-label={t.programmes} title={t.programmes}><CalendarDays />{shape !== 'low' && <span>{t.programmes}</span>}</Link>}
      {playing && playing.qualities.length > 1 && <button className={look} onClick={() => setMenu('quality')} aria-label={`${t.quality}: ${quality}`} title={t.quality}>{shape === 'tall' && <SlidersHorizontal />}<span>{quality}</span></button>}
      {playing && (playing.audio.length > 1 || playing.subtitles.length > 0) && <button className={look} onClick={() => setMenu('sound')} aria-label={t.soundAndSubtitles} title={t.soundAndSubtitles}><Captions />{shape !== 'low' && <span>{shape === 'wide' ? t.soundAndSubtitles : playing.subtitles.length > 0 ? t.subtitles : t.sound}</span>}</button>}
      {/* Phones have buttons for the sound. */}
      {shape === 'wide' && <button className="button clear round" onClick={playback.mute} aria-label={muted ? t.unmute : t.mute} title={muted ? t.unmute : t.mute}>{muted ? <VolumeX /> : <Volume2 />}</button>}
      {canFill && <button className={shape === 'tall' ? look : 'button clear round'} onClick={fullscreen} aria-label={full ? t.leaveFullscreen : t.fullscreen} title={full ? t.leaveFullscreen : t.fullscreen}>{full ? <Minimize /> : <Maximize />}{shape === 'tall' && <span>{t.fullscreen}</span>}</button>}
    </>
  )

  return (
    <div className="player" ref={frame} data-shape={shape} data-shown={shown} onPointerMove={wake} onPointerDown={wake}>
      <div className="player-picture">
        <video ref={playback.attach} playsInline onClick={() => { if (matchMedia('(hover: hover)').matches) playback.toggle(); else if (shown && awake) sleep() }} />
        {playing && subtitles !== null && <Subtitles key={`${playing.id} ${subtitles}`} position={playback.position} address={playing.address.replace('index.m3u8', `subtitles-${subtitles}.vtt`)} raised={shown} />}
        <AnimatePresence>{waiting && !trouble && <motion.div className="player-wait" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ delay: 0.25 }} role="status"><span className="ring" /><span>{t.loading}</span></motion.div>}</AnimatePresence>
      </div>

      {shape === 'tall' ? (
        <>
          {back}
          <div className="player-panel">
            {name}
            {sorry || (
              <>
                <div className="player-time">
                  {(moment || nextEpisode) && <div className="player-now">{moment}{toLive || zapper || nextEpisode}</div>}
                  {line}
                </div>
                {moves}
                <div className="player-choices">{choices}</div>
              </>
            )}
          </div>
        </>
      ) : (
        <>
          {sorry}
          <div className="player-top">
            {back}
            {name}
            {shape === 'low' && !trouble && choices}
          </div>
          {!trouble && !waiting && moves}
          {!trouble && (
            <div className="player-bottom">
              {shape === 'low' ? (moment || nextEpisode) && <div className="player-now">{moment}{toLive || zapper || nextEpisode}</div> : moment}
              {line}
              {shape === 'wide' && (
                <div className="player-buttons">
                  {playback.channel && (toLive || <span className="is-live">{t.isLive}</span>)}
                  {zapper}
                  {channel.restart && <button className="button clear" onClick={channel.restart}><SkipBack />{t.fromStart}</button>}
                  {channel.following && <button className="button clear round" onClick={channel.following} aria-label={t.nextProgramme} title={t.nextProgramme}><SkipForward /></button>}
                  {nextEpisode}
                  <span className="space" />
                  {choices}
                </div>
              )}
            </div>
          )}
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

/** A picture can only start a few seconds before what was asked. */
const EARLY = 6

/** What is around a moment of a channel: the programme, its neighbours. */
function useChannel(playback: Playback, time: number) {
  const { profile } = useMe()
  const id = playback.wanted.title
  const [now, setNow] = useState(playback.now)
  useEffect(() => {
    if (!playback.channel) return
    const every = setInterval(() => setNow(playback.now()), 1000)
    return () => clearInterval(every)
  }, [playback])

  const title = useQuery(queries.title(profile.id, id)).data?.title
  const channels = useQuery({ ...queries.channels(profile.id, title?.market ?? profile.market, title?.event ?? false), enabled: playback.channel && !!title })
  const channel = channels.data?.find((c) => c.title.id === id)
  playback.kept = channel?.replay_days ?? 0
  const schedule = useQuery({ ...queries.schedule(profile.id, id), enabled: playback.channel && !!title?.guide })
  const programmes = useMemo<Programme[]>(
    () => schedule.data?.programmes ?? [channel?.now, channel?.next].filter((p) => p != null),
    [schedule.data, channel?.now, channel?.next],
  )
  const index = playback.channel ? programmes.findLastIndex((p) => p.start <= time + EARLY) : -1
  const programme = [programmes[index]].find((p) => p && time < p.stop)
  const following = programmes[index + 1]

  const beside = useMemo(() => {
    const same = channels.data?.filter((c) => c.topic === channel?.topic) ?? []
    const at = same.findIndex((c) => c.title.id === id)
    return at < 0 || same.length < 2 ? {} : { down: playPath(same.at(at - 1)!.title.id), up: playPath(same[(at + 1) % same.length]!.title.id) }
  }, [channels.data, channel?.topic, id])

  return {
    ...beside, now, programme, programmes,
    /** To the start of the programme, or of the one before for who is there already. */
    restart: playback.kept > 0 && programme ? () => {
      const before = time - programme.start < 15 ? programmes[index - 1] : undefined
      playback.seek((before ?? programme).start + 1)
    } : undefined,
    /** Only what was already on. */
    following: index >= 0 && following && following.start < now ? () => playback.seek(following.start + 1) : undefined,
  }
}

function useEpisodes({ profile, title, season, number }: Wanted) {
  const t = useSpeech()
  const { data } = useQuery({ ...queries.episodes(profile, title), enabled: title.startsWith('series:') })
  const index = data?.episodes.findIndex((e) => e.season === season && e.number === number) ?? -1
  const episode = data?.episodes[index]
  const following = index >= 0 ? data?.episodes[index + 1] : undefined
  return {
    name: episode && `${t.season(episode.season)}, ${t.episode(episode.number).toLocaleLowerCase()}${episode.name ? ` : ${episode.name}` : ''}`,
    next: following && playPath(title, following),
  }
}

/** Remembers how far this person got in a film or an episode: regularly, and
    when leaving. */
function useProgress(playback: Playback) {
  const { playing } = useSyncExternalStore(playback.subscribe, playback.get)
  useEffect(() => {
    const { profile, title, season, number } = playback.wanted
    const duration = playing?.duration
    if (!playing || !duration) return
    let saved = -1
    const save = () => {
      const at = Math.floor(playback.position())
      if (at === saved || at < 15) return
      saved = at
      void fetch('/api/progress', {
        method: 'PUT', keepalive: true, headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ profile, title, version: playing.version, season: season ?? 0, number: number ?? 0, position: Math.min(at, duration), duration }),
      }).then(personalChanged, () => {})
    }
    const every = setInterval(save, 10_000)
    return () => { clearInterval(every); save() }
  }, [playback, playing])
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
      ['seekbackward', (e) => playback.jump(-(e.seekOffset ?? 10))],
      ['seekforward', (e) => playback.jump(e.seekOffset ?? 10)],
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

function Sorry({ trouble, t, retry, toLive }: { trouble: Trouble; t: Speech; retry: () => void; toLive?: () => void }) {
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
      </div>
    </div>
  )
}
