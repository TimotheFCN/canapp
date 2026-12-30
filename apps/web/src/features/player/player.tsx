import { useQuery } from '@tanstack/react-query'
import {
  ArrowLeft,
  CalendarDays,
  Captions,
  ChevronDown,
  ChevronUp,
  CirclePlay,
  Maximize,
  Minimize,
  MonitorPlay,
  Pause,
  Play,
  RotateCcw,
  RotateCw,
  SkipBack,
  SkipForward,
  TriangleAlert,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode } from 'react'
import { Link, useNavigate, useParams, useSearchParams } from 'react-router'
import { Below, type Zapping } from './below'
import { Broadcast } from './broadcast'
import { hasOther, nameOf, QualityMenu, SoundMenu } from './menus'
import { Playback, type Trouble, type Wanted } from './playback'
import { ITS_OWN, useFullscreen, useShape } from './shape'
import { Subtitles } from './subtitles'
import { clock, late } from './times'
import { Timeline } from './timeline'
import { personalChanged, type Programme, queries, type Track } from '../../api'
import { useSession } from '../../app/session'
import { useAmbientLight } from '../../components/ambient-background'
import { ChannelLogo } from '../../components/picture'
import { Swap } from '../../components/swap'
import { type I18n, useI18n } from '../../i18n'
import { logoOf, sized } from '../../lib/images'
import { channelPath, playPath } from '../../lib/paths'
import { QUALITY } from '../../lib/quality'
import { Guide, type Inside } from '../guide/guide'

export function Player() {
  const { id = '' } = useParams()
  const [query] = useSearchParams()
  const { profile } = useSession()
  const zapping = useState(false)
  const number = (name: string) => (query.has(name) ? Number(query.get(name)) : undefined)
  const wanted: Wanted = {
    profile: profile.id,
    title: id,
    season: number('season'),
    number: number('number'),
    version: number('version'),
    at: number('at'),
  }
  return <Screen key={`${id} ${query}`} wanted={wanted} zapping={zapping} />
}

function Screen({ wanted, zapping }: { wanted: Wanted; zapping: Zapping }) {
  const t = useI18n()
  const go = useNavigate()
  const id = wanted.title
  const [playback] = useState(() => new Playback(id.startsWith('live:'), wanted))
  const { playing, trouble, missed, waiting, paused, muted, ended, time, live } = useSyncExternalStore(
    playback.subscribe,
    playback.get,
  )
  const page = useQuery(queries.title(wanted.profile, id))
  const title = page.data?.title
  const channel = useChannel(playback, time)
  const episodes = useEpisodes(wanted)
  useProgress(playback)
  useAmbientLight(playback.channel ? logoOf(id, wanted.profile, title?.image) : sized(title?.image, 'w342'))
  // Until there is a first picture, that of the title.
  const [begun, setBegun] = useState(false)
  if (!waiting && !begun) setBegun(true)

  const [guide, setGuide] = useState(false)
  const [menu, setMenu] = useState<{ of: 'sound' | 'quality'; from: HTMLElement }>()
  const [awake, wake, sleep] = useAwake()
  const frame = useRef<HTMLDivElement>(null)
  const shape = useShape(frame)
  const { full, change: fullscreen, itsOwn } = useFullscreen(frame)
  const shown = shape === 'tall' || awake || paused || !!trouble || waiting || !!menu || ended

  const leave = useCallback(() => {
    if (history.state?.idx > 0) void go(-1)
    else
      void go(!playback.channel ? `/title/${encodeURIComponent(id)}` : wanted.at ? channelPath(id) : '/live', {
        replace: true,
      })
  }, [go, id, playback, wanted.at])
  const instead = useCallback(
    (path: string | undefined) => {
      if (path) void go(path, { replace: true })
    },
    [go],
  )
  const { up, down } = channel
  // Beside the picture the days stay there, to try another programme. A phone on
  // its side has room for them or for the picture.
  const at = channel.programme?.start ?? Math.floor(time / 60) * 60
  const inside = useMemo<Inside>(
    () => ({
      at,
      play: (p) => {
        if (p) playback.seek(p.start + 1)
        else playback.toLive()
        if (shape !== 'wide') setGuide(false)
      },
    }),
    [at, playback, shape],
  )
  const { next } = episodes
  useEffect(() => {
    if (ended) instead(next)
  }, [ended, next, instead])

  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (menu || e.ctrlKey || e.metaKey || e.altKey) return
      const [away, among] = [
        guide && e.key === 'Escape',
        e.target instanceof Element && e.target.closest('.player-guide'),
      ]
      if (away) return setGuide(false)
      if (among) return
      const actions: Record<string, () => void> = {
        ' ': playback.toggle,
        k: playback.toggle,
        f: fullscreen,
        m: playback.mute,
        Escape: leave,
        ArrowLeft: () => playback.jump(e.shiftKey ? -60 : -10),
        ArrowRight: () => playback.jump(e.shiftKey ? 60 : 10),
        ArrowUp: () => instead(up),
        ArrowDown: () => instead(down),
      }
      wake()
      const action = actions[e.key]
      if (!action || (e.key === ' ' && e.target instanceof Element && e.target.closest('button, a'))) return
      e.preventDefault()
      action()
    }
    window.addEventListener('keydown', press)
    return () => window.removeEventListener('keydown', press)
  }, [menu, guide, playback, fullscreen, instead, up, down, leave, wake])

  // Nothing chosen: what the server suggests.
  const [wish, setWish] = useState<Track | null>()
  const subtitles = playing ? alike(playing.subtitles, wish, playing.subtitles_suggested ?? null) : null

  const duration = playing?.duration ?? 0
  // What does not come does not get late.
  const isLive = trouble ? live : playback.isLive(time)
  const heading = playback.channel
    ? { name: channel.programme?.title || title?.name, more: channel.programme && title?.name }
    : { name: title?.name, more: episodes.name }

  useMediaKeys(
    playback,
    heading.name,
    heading.more,
    sized(title?.image, 'w500'),
    () => instead(playback.channel ? up : next),
    up ? () => instead(down) : undefined,
  )

  const name = (
    <div className="player-title">
      <span>{heading.name}</span>
      {heading.more && <span className="quiet">{heading.more}</span>}
    </div>
  )
  const back =
    shape === 'wide' ? (
      <button className="button clear" onClick={leave}>
        <ArrowLeft />
        {t.back}
      </button>
    ) : (
      <button className="button clear round" onClick={leave} aria-label={t.back}>
        <ArrowLeft />
      </button>
    )
  const sorry = trouble && (
    <Sorry
      trouble={trouble}
      t={t}
      retry={playback.retry}
      toLive={playback.channel && !live ? playback.toLive : undefined}
    />
  )

  const line = playback.channel ? (
    <Broadcast
      time={time}
      now={channel.now}
      oldest={playback.oldest()}
      programmes={channel.programmes}
      live={isLive}
      seek={playback.seek}
      toLive={playback.toLive}
    />
  ) : (
    <Timeline time={time} duration={duration} seek={playback.seek} label={t.position} />
  )
  const moment = playback.channel && (
    <p className="player-moment numbers">
      <strong>{t.moment(time)}</strong>
      {!isLive && <span aria-label={t.late(clock(channel.now - time))}>{late(channel.now - time)}</span>}
      {isLive && shape !== 'wide' && <span>{t.isLive}</span>}
      {missed && isLive && <span role="status">{t.noReplay}</span>}
    </p>
  )
  const toLive = playback.channel && !isLive && (
    <button className="button clear" onClick={playback.toLive}>
      <CirclePlay />
      {t.toLive}
    </button>
  )
  const zapper = up && isLive && (
    <div className="zapper spare" role="group" aria-label={t.channel}>
      <button
        className="button plain round"
        onClick={() => instead(down)}
        aria-label={t.channelDown}
        title={t.channelDown}
      >
        <ChevronDown />
      </button>
      <span aria-hidden="true">{t.channel}</span>
      <button className="button plain round" onClick={() => instead(up)} aria-label={t.channelUp} title={t.channelUp}>
        <ChevronUp />
      </button>
    </div>
  )
  const nearEnd = duration > 0 && duration - time < 40
  const nextEpisode = next && (shape === 'wide' || nearEnd) && (
    <button className={`button ${nearEnd ? 'main' : 'clear'}`} onClick={() => instead(next)}>
      <SkipForward />
      {t.nextEpisode}
    </button>
  )

  const quality = playing && QUALITY[playing.quality]
  const soundName = !playing?.subtitles.length ? t.sound : playing.audio.length > 1 ? t.soundAndSubtitles : t.subtitles
  const qualityChoice = playing && (playing.qualities.length > 1 || hasOther(playing, playback)) && (
    <button
      className="button clear"
      aria-haspopup="dialog"
      onClick={(e) => setMenu({ of: 'quality', from: e.currentTarget })}
      aria-label={`${t.quality}: ${quality}`}
      title={t.quality}
    >
      {quality}
    </button>
  )
  const soundChoice = playing && (playing.audio.length > 1 || playing.subtitles.length > 0) && (
    <button
      className="button clear"
      aria-haspopup="dialog"
      onClick={(e) => setMenu({ of: 'sound', from: e.currentTarget })}
      aria-label={soundName}
      title={soundName}
    >
      <Captions />
      {shape === 'wide' && <span className="word">{soundName}</span>}
    </button>
  )
  const whole = (
    <button
      disabled={ITS_OWN && !begun}
      className="button clear round"
      onClick={fullscreen}
      aria-label={full ? t.leaveFullscreen : t.fullscreen}
      title={full ? t.leaveFullscreen : t.fullscreen}
    >
      {full ? <Minimize /> : <Maximize />}
    </button>
  )
  const choices = (
    <>
      {playback.channel && title?.guide && (
        <button
          className="button clear"
          aria-expanded={guide}
          onClick={() => setGuide(!guide)}
          aria-label={t.guide}
          title={t.guide}
        >
          <CalendarDays />
          {shape === 'wide' && <span className="word">{t.guide}</span>}
        </button>
      )}
      {qualityChoice}
      {soundChoice}
      {whole}
    </>
  )

  // To the programme or the episode beside this one: with the other moves on a
  // phone on its side, in words where there is room, and upright in the list.
  const again = channel.restart ?? (next ? () => playback.seek(0) : undefined)
  const onward = channel.following ?? (next ? () => instead(next) : undefined)
  const onwardName = playback.channel ? t.nextProgramme : t.nextEpisode
  const beside = shape === 'low' && (playback.channel || !!next)
  const moves = (
    <div className="player-moves">
      {shape === 'tall' && <span>{qualityChoice}</span>}
      {beside && (
        <button className="button clear round" onClick={again} disabled={!again} aria-label={t.fromStart}>
          <SkipBack />
        </button>
      )}
      <button
        className="button clear round jump"
        onClick={() => playback.jump(-10)}
        aria-label={t.backTen}
        title={t.backTen}
      >
        <RotateCcw />
        <span>10</span>
      </button>
      <button className="button clear round big" onClick={playback.toggle} aria-label={paused ? t.play : t.pause}>
        <Swap of={String(paused)}>{paused ? <Play fill="currentColor" /> : <Pause fill="currentColor" />}</Swap>
      </button>
      <button
        className="button clear round jump"
        onClick={() => playback.jump(10)}
        aria-label={t.forwardTen}
        title={t.forwardTen}
        disabled={isLive}
      >
        <RotateCw />
        <span>10</span>
      </button>
      {beside && (
        <button className="button clear round" onClick={onward} disabled={!onward} aria-label={onwardName}>
          <SkipForward />
        </button>
      )}
      {shape === 'tall' && <span>{soundChoice}</span>}
    </div>
  )

  const days = guide && shape !== 'tall' && (
    <aside className="player-guide" aria-label={t.guide}>
      <div className="player-guide-top">
        <h2>{t.guide}</h2>
        <button className="button clear round" onClick={() => setGuide(false)} aria-label={t.close}>
          <X />
        </button>
      </div>
      <Guide id={id} inside={inside} />
    </aside>
  )

  return (
    <div
      className="player"
      ref={frame}
      data-shape={shape}
      data-shown={shown}
      data-guide={guide}
      onPointerMove={wake}
      onPointerDown={wake}
    >
      {shape === 'tall' && (
        <div className="player-head">
          {back}
          {name}
          {whole}
        </div>
      )}
      <div className="player-picture">
        <video
          ref={playback.attach}
          playsInline
          onClick={() => {
            if (matchMedia('(hover: hover)').matches) playback.toggle()
            else if (shown && awake) sleep()
          }}
        />
        {playing && subtitles !== null && (
          <Subtitles
            key={`${playing.id} ${subtitles}`}
            name={nameOf(playing.subtitles, subtitles, t)}
            language={playing.subtitles.find((s) => s.index === subtitles)?.language ?? ''}
            video={playback.video}
            itsOwn={itsOwn}
            position={playback.position}
            address={playing.address.replace('index.m3u8', `subtitles-${subtitles}.vtt`)}
            raised={shown}
          />
        )}
        {!trouble && page.data?.details.backdrop && (
          <img className="player-cover" data-over={begun} src={sized(page.data.details.backdrop, 'w1280')} alt="" />
        )}
        {shape === 'tall' && sorry}
        {waiting && !trouble && (
          <div className="player-wait" role="status">
            {!begun && playback.channel && title && (
              <ChannelLogo id={id} name={title.name} profile={wanted.profile} image={title.image} />
            )}
            <span className="ring" />
            <span>{t.loading}</span>
          </div>
        )}
      </div>

      {shape === 'tall' ? (
        <>
          {(playback.channel || !trouble) && (
            <div className="player-panel">
              {moment && (
                <div className="player-now">
                  {moment}
                  {toLive || zapper}
                </div>
              )}
              {!trouble && line}
              {!trouble && moves}
              {nextEpisode}
            </div>
          )}
          <section className="player-guide" aria-label={playback.channel ? t.guide : heading.name}>
            <Below
              id={id}
              season={wanted.season}
              number={wanted.number}
              channels={channel.beside}
              inside={inside}
              zapping={zapping}
            />
          </section>
        </>
      ) : (
        <>
          {days}
          {sorry}
          <div className="player-top">
            {back}
            {name}
            {shape === 'low' && !trouble && choices}
          </div>
          {shape === 'low' && !trouble && !waiting && moves}
          {!trouble && (
            <div className="player-bottom">
              {shape === 'low' && (moment || nextEpisode) && (
                <div className="player-now">
                  {moment}
                  {toLive || zapper || nextEpisode}
                </div>
              )}
              {line}
              {shape === 'wide' && (
                <div className="player-buttons">
                  {moves}
                  <button
                    className="button clear round"
                    onClick={playback.mute}
                    aria-label={muted ? t.unmute : t.mute}
                    title={muted ? t.unmute : t.mute}
                  >
                    {muted ? <VolumeX /> : <Volume2 />}
                  </button>
                  {moment}
                  {playback.channel && (toLive || <span className="is-live">{t.isLive}</span>)}
                  <span className="space" />
                  {zapper}
                  {channel.restart && (
                    <button
                      className="button clear spare"
                      onClick={channel.restart}
                      aria-label={t.fromStart}
                      title={t.fromStart}
                    >
                      <SkipBack />
                      <span className="word">{t.fromStart}</span>
                    </button>
                  )}
                  {channel.following && (
                    <button
                      className="button clear round spare"
                      onClick={channel.following}
                      aria-label={t.nextProgramme}
                      title={t.nextProgramme}
                    >
                      <SkipForward />
                    </button>
                  )}
                  {nextEpisode}
                  {choices}
                </div>
              )}
            </div>
          )}
        </>
      )}

      {menu?.of === 'quality' && playing && (
        <QualityMenu playing={playing} playback={playback} from={menu.from} close={() => setMenu(undefined)} />
      )}
      {menu?.of === 'sound' && playing && (
        <SoundMenu
          playing={playing}
          playback={playback}
          from={menu.from}
          subtitles={subtitles}
          chooseSubtitles={setWish}
          close={() => setMenu(undefined)}
        />
      )}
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
  const { profile } = useSession()
  const id = playback.wanted.title
  const [now, setNow] = useState(playback.now)
  useEffect(() => {
    if (!playback.channel) return
    const every = setInterval(() => setNow(playback.now()), 1000)
    return () => clearInterval(every)
  }, [playback])

  const title = useQuery(queries.title(profile.id, id)).data?.title
  const channels = useQuery({
    ...queries.channels(profile.id, title?.market ?? profile.market, title?.event ?? false),
    enabled: playback.channel && !!title,
  })
  const channel = channels.data?.find((c) => c.title.id === id)
  // oxlint-disable-next-line react/immutability -- Playback is a plain object, not React state; this render reads it again below.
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
    return at < 0 || same.length < 2
      ? { beside: [] }
      : {
          beside: same,
          down: playPath(same.at(at - 1)!.title.id),
          up: playPath(same[(at + 1) % same.length]!.title.id),
        }
  }, [channels.data, channel?.topic, id])

  return {
    ...beside,
    now,
    programme,
    programmes,
    /** To the start of the programme, or of the one before for who is there already. */
    restart:
      playback.kept > 0 && programme
        ? () => {
            const before = time - programme.start < 15 ? programmes[index - 1] : undefined
            playback.seek((before ?? programme).start + 1)
          }
        : undefined,
    /** Only what was already on. */
    following: index >= 0 && following && following.start < now ? () => playback.seek(following.start + 1) : undefined,
  }
}

function useEpisodes({ profile, title, season, number }: Wanted) {
  const t = useI18n()
  const { data } = useQuery({ ...queries.episodes(profile, title), enabled: title.startsWith('series:') })
  const index = data?.episodes.findIndex((e) => e.season === season && e.number === number) ?? -1
  const episode = data?.episodes[index]
  const following = index >= 0 ? data?.episodes[index + 1] : undefined
  return {
    name:
      episode &&
      `${t.season(episode.season)}, ${t.episode(episode.number).toLocaleLowerCase()}${episode.name ? ` : ${episode.name}` : ''}`,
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
        method: 'PUT',
        keepalive: true,
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          profile,
          title,
          version: playing.version,
          season: season ?? 0,
          number: number ?? 0,
          position: Math.min(at, duration),
          duration,
        }),
      }).then(personalChanged, () => {})
    }
    const every = setInterval(save, 10_000)
    return () => {
      clearInterval(every)
      save()
    }
  }, [playback, playing])
}

/** The keys of a keyboard, headphones or a locked phone, and what they show. */
function useMediaKeys(
  playback: Playback,
  title: string | undefined,
  artist: string | undefined,
  picture: string | undefined,
  next: () => void,
  previous: (() => void) | undefined,
) {
  const { playing, paused } = useSyncExternalStore(playback.subscribe, playback.get)
  const go = useRef({ next, previous })
  useEffect(() => {
    go.current = { next, previous }
  })
  const hasPrevious = !!previous
  useEffect(() => {
    const session = navigator.mediaSession
    if (!session || !playing) return
    session.metadata = new MediaMetadata({ title, artist, artwork: picture ? [{ src: picture }] : [] })
    const keys: [MediaSessionAction, MediaSessionActionHandler | null][] = [
      ['play', playback.toggle],
      ['pause', playback.toggle],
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
  useEffect(() => {
    if (navigator.mediaSession) navigator.mediaSession.playbackState = paused ? 'paused' : 'playing'
  }, [paused])
}

/** How long the buttons stay after the last touch, in milliseconds. */
const AWAKE_FOR = 4000

/** The buttons leave when nobody touches anything. */
function useAwake() {
  const [awake, setAwake] = useState(true)
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const wake = useCallback(() => {
    setAwake(true)
    clearTimeout(timer.current)
    timer.current = setTimeout(() => setAwake(false), AWAKE_FOR)
  }, [])
  // Awake at first, as if just touched.
  useEffect(() => {
    timer.current = setTimeout(() => setAwake(false), AWAKE_FOR)
    return () => clearTimeout(timer.current)
  }, [])
  return [awake, wake, useCallback(() => setAwake(false), [])] as const
}

function Sorry({ trouble, t, retry, toLive }: { trouble: Trouble; t: I18n; retry: () => void; toLive?: () => void }) {
  const { account } = useSession()
  const mayAdd = account.kind === 'admin' || account.may_add_sources
  // Nobody of this account: who else is watching stays unsaid.
  const people = trouble.reason === 'busy' ? new Intl.ListFormat(t.language).format(trouble.watching) : ''
  const [icon, title, hint] = (
    {
      busy: people
        ? [<MonitorPlay key="" />, t.busy, t.busyBy(people)]
        : [<MonitorPlay key="" />, t.allBusy, t.unreachableHint],
      unreachable: [<TriangleAlert key="" />, t.unreachable, t.unreachableHint],
      unsupported: [<TriangleAlert key="" />, t.unsupported, t.unsupportedHint],
      'not-playable': [<TriangleAlert key="" />, t.notPlayable, mayAdd ? t.notPlayableHint : undefined],
      'no-replay': [<TriangleAlert key="" />, t.noReplay],
      replaced: [<TriangleAlert key="" />, t.wrong, t.wrongHint],
      wrong: [<TriangleAlert key="" />, t.wrong, t.wrongHint],
    } satisfies Record<Trouble['reason'], [ReactNode, string, string?]>
  )[trouble.reason]
  return (
    <div className="message player-sorry" role="alert">
      {icon}
      <h2>{title}</h2>
      {hint && <p className="quiet">{hint}</p>}
      <div className="actions">
        {toLive && (
          <button className="button main" onClick={toLive}>
            {t.toLive}
          </button>
        )}
        {trouble.reason === 'not-playable' ? (
          <Link to={!mayAdd ? '/' : account.kind === 'admin' ? '/admin' : '/settings'} className="button main">
            {mayAdd ? t.addSubscription : t.toHome}
          </Link>
        ) : (
          <button className={`button ${toLive ? 'clear' : 'main'}`} onClick={retry}>
            {t.retry}
          </button>
        )}
      </div>
    </div>
  )
}
