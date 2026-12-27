import Hls, { type HlsConfig, type LevelDetails } from 'hls.js/light'
import { below, lowest, screenQuality, Slowness } from './quality'
import { api, type Playing, type PlayRequest, type Quality, type Refusal } from '../../api'
import { present } from '../../lib/clock'

/** What this browser can show, without converting the picture. */
const CODECS = (() => {
  const can = (type: string) => Hls.getMediaSource()?.isTypeSupported(`video/mp4; codecs="${type}"`) ?? false
  const types = { h264: 'avc1.640028', hevc: 'hvc1.1.6.L120.B0', av1: 'av01.0.08M.08', vp9: 'vp09.00.40.08' }
  return Object.entries(types)
    .filter(([, type]) => can(type))
    .map(([name]) => name)
})()

/** Loads the list of something that ends. hls.js asks for it again after the
    length of a part. A film is received faster than that, and its parts can be
    long: ask every two seconds, or the picture stops at the end of the first one.

    A film that starts in the middle has a gap before: the time of the video
    element is then that of the film, for whoever shows it. */
const listLoader = (gap: number) =>
  class extends Hls.DefaultConfig.loader {
    override load(...[context, config, callbacks]: Parameters<InstanceType<typeof Hls.DefaultConfig.loader>['load']>) {
      super.load(context, config, {
        ...callbacks,
        onSuccess: (response, ...rest) => {
          if (typeof response.data === 'string') {
            const list = response.data.replace(/(?<=#EXT-X-TARGETDURATION:)\d+/, '2')
            response.data =
              gap > 0 ? list.replace('#EXTINF:', `#EXTINF:${gap},\n#EXT-X-GAP\nbefore.m4s\n#EXTINF:`) : list
          }
          callbacks.onSuccess(response, ...rest)
        },
      })
    }
  }

/** The server gives one stream to each window, so changing channel works even
    when the subscription allows only one. */
const WINDOW = Array.from(crypto.getRandomValues(new Uint32Array(4)), (n) => n.toString(36)).join('')

/** Sources write what they keep of a channel a little late. */
const KEPT_AFTER = 40
/** On a channel, a source that kept nothing for so long is left for live. */
const NOTHING_FOR = 15 * 60
/** Seconds, and the most that is still called live. */
const SETTLES_WITHIN = 8
const BEHIND = 40
/** Not live any more, on top of what the player keeps ready. */
const LATE = 8
/** At most, for full screen to close on an iPhone. */
const CLOSING = 1000
/** How long a network that was too slow is not tried again. */
const SLOW_FOR = 30 * 60_000
/** Several presses in a row are one jump. */
const PRESSES = 400

const stop = (id: string) => void fetch(`/api/stop/${id}`, { method: 'POST', keepalive: true })

export type Trouble = Refusal | { reason: 'wrong' }

/** What to play. `at` is a moment: in a film, seconds since the beginning; on a
    channel, Unix seconds, or nothing for what is on now. */
export type Wanted = Pick<PlayRequest, 'profile' | 'title' | 'season' | 'number' | 'version' | 'at'>

export interface State {
  playing?: Playing
  trouble?: Trouble
  waiting: boolean
  /** Wished by the person, or by the phone: the element also stops by itself
      each time it changes stream, and says nothing when it recovers. */
  paused: boolean
  muted: boolean
  ended: boolean
  /** The moment of the picture. */
  time: number
  /** A channel went back to live, because what was asked was not kept. */
  missed: boolean
  /** On a channel: the stream of what is on now, even if a person went back in
      it a little, and not one of a past moment. */
  live: boolean
}

/** Plays one title in a video element: asks the server for a stream, moves in it,
    and gets another one when it fails. */
export class Playback {
  /** Chosen by the person, and kept from one channel or episode to the next. */
  static quality: Quality | undefined
  /** The most that the network can bring, if it was too slow for more. */
  static #slow: { most: Quality; until: number } | undefined

  /** How many days of the channel the source keeps. */
  kept = 0
  #state: State
  #listeners = new Set<() => void>()
  #video!: HTMLVideoElement
  #hls: Hls | undefined
  #slowness: Slowness | undefined
  /** What was received of a film, in the time of the element. */
  #list: LevelDetails | undefined
  /** Where the element starts. */
  #first = 0
  /** The number of the latest request: earlier ones are dropped. */
  #latest = 0
  /** The picture stands still until the new one is there. */
  #moving = true
  /** The new stream was not played yet. */
  #starting = false
  /** Where the presses on a button lead, until they are over. */
  #going: { from: number; to: number; soon: ReturnType<typeof setTimeout> } | undefined
  /** Live: the moment at which the video element counts zero. */
  #zero: number | undefined
  /** Live: how far behind the player starts. Sources first send what they have,
      and hls.js begins in the middle of it. */
  #behind = 0
  #settled = false
  /** How long a channel takes to arrive, once the server knows. */
  #delay = 0
  #failures = 0
  /** Versions that failed here, or that the person set aside. */
  #avoid: number[] = []
  /** The language chosen by the person. */
  #sound: string | undefined

  constructor(
    readonly channel: boolean,
    readonly wanted: Wanted,
  ) {
    const live = channel && wanted.at == null
    this.#state = {
      missed: false,
      waiting: true,
      paused: false,
      muted: false,
      ended: false,
      live,
      time: wanted.at ?? (channel ? present() : 0),
    }
  }

  get = () => this.#state
  subscribe = (listener: () => void) => {
    this.#listeners.add(listener)
    return () => {
      this.#listeners.delete(listener)
    }
  }
  #set(change: Partial<State>) {
    this.#state = { ...this.#state, ...change }
    for (const tell of this.#listeners) tell()
  }

  /** Starts in this element. Returns how to stop. */
  attach = (video: HTMLVideoElement) => {
    this.#video = video
    const over = new AbortController()
    const on = (name: string, act: () => void) => video.addEventListener(name, act, over)
    on('play', () => this.#set({ paused: false }))
    // The iPhone pauses as its full screen starts to close, and once more when it
    // has. Who watched goes on watching.
    let [stopped, left] = [-Infinity, -Infinity]
    on('pause', () => {
      if (this.#changing()) return
      stopped = performance.now()
      if (stopped - left < CLOSING && !this.#state.paused) return this.#play()
      this.#settled = true
      this.#set({ paused: true })
    })
    on('webkitendfullscreen', () => {
      if (!video.paused || performance.now() - stopped > 100) return
      left = performance.now()
      this.#play()
    })
    on('waiting', () => {
      if (!this.#changing() && !video.seeking && !this.#state.paused) this.#slowness?.stopped()
      this.#set({ waiting: true })
    })
    on('playing', () => this.#set({ waiting: false }))
    on('canplay', () => this.#set({ waiting: false }))
    on('volumechange', () => this.#set({ muted: video.muted }))
    on('timeupdate', () => {
      if (this.#changing()) return
      const time = this.position()
      if (this.#state.live && !this.#settled) {
        this.#behind = Math.min(this.now() - time, BEHIND)
        this.#settled = video.currentTime - (video.played.length ? video.played.start(0) : 0) > SETTLES_WITHIN
      }
      this.#set({ time })
    })
    on('ended', () => {
      if (!this.channel) return this.#set({ ended: true })
      // What is kept ends just before the present, after three hours, or where
      // the channel was started again. The next file starts at a whole minute.
      const at = Math.ceil(this.position() / 60) * 60
      void this.start(at > this.#newest() ? undefined : at)
    })
    for (const name of ['loadeddata', 'canplay', 'seeked']) on(name, this.#begin)
    // Moved by the player of the phone or the lock screen, which know nothing of
    // what was received.
    on('seeking', () => {
      this.#slowness?.jumped()
      if (this.channel || this.#moving || this.#starting || this.#received(video.currentTime) !== undefined) return
      this.#soon(this.position(), video.currentTime)
    })
    // hls.js says nothing when the browser's decoder gives up.
    on('error', () => {
      if (video.error?.code === MediaError.MEDIA_ERR_DECODE) this.#repair(true)
    })
    const network = setInterval(() => this.#slowness?.tick(), 1000)
    const leave = () => {
      if (this.#state.playing) stop(this.#state.playing.id)
    }
    window.addEventListener('pagehide', leave, over)
    const calm = setInterval(() => {
      if (!video.paused) this.#failures = 0
    }, 60_000)
    void this.start(this.wanted.at ?? undefined)
    return () => {
      this.#latest++
      clearTimeout(this.#going?.soon)
      // Without a stream, the element forgets where it was.
      this.#set({ time: this.position() })
      this.#moving = true
      over.abort()
      clearInterval(calm)
      clearInterval(network)
      this.#hls?.destroy()
      leave()
    }
  }

  /** On a channel: the moment of what arrives live now. */
  now = () => present() - this.#delay

  /** Whether someone at this moment watches live, as far as a player can. */
  isLive = (at: number) =>
    this.channel && this.#state.live && this.now() - at < LATE + Math.max(this.#behind, this.#hls?.targetLatency ?? 0)

  /** The moment at which the video element counts zero. */
  #origin() {
    if (!this.channel) return 0
    const { playing, time } = this.#state
    return playing ? (playing.at ?? (this.#zero ?? present() - this.#video.currentTime) - this.#delay) : time
  }

  /** The element has no picture of its own yet, or not the right one. */
  #changing = () => this.#moving || this.#starting

  position = () => {
    if (this.#going) return this.#going.to
    if (this.#changing()) return this.#state.time
    const at = this.#origin() + (this.#video?.currentTime ?? 0)
    return this.channel ? Math.min(at, this.now()) : at
  }

  /** The first moment that can be watched. */
  oldest = () => {
    if (!this.channel) return 0
    if (this.kept > 0) return this.now() - this.kept * 86400 + 300
    const v = this.#video
    return this.#moving || !v?.seekable.length ? this.now() : this.#origin() + v.seekable.start(0) + 1
  }

  /** The last one, apart from the live stream. */
  #newest() {
    return this.channel ? Math.min(this.now(), present() - KEPT_AFTER) : (this.#state.playing?.duration ?? Infinity) - 3
  }

  /** What to ask for to go on from there with another stream: who watches live
      stays there, and who does not is never brought there. */
  #from(at: number) {
    const live = this.channel && (!this.kept || this.isLive(at))
    return live ? undefined : Math.min(at, this.#newest())
  }

  #ask(at?: number, audio?: number, before?: number) {
    // Counted back from live, or a moment that was chosen by its time.
    const delay = at !== undefined && this.#state.live ? this.#delay : undefined
    const slow = Playback.#slow
    const body: PlayRequest = {
      ...this.wanted,
      at: at === undefined ? undefined : Math.floor(at),
      delay,
      before,
      audio,
      sound: this.#sound,
      quality: Playback.quality,
      codecs: CODECS,
      screen: lowest(screenQuality(), slow && slow.until > performance.now() ? slow.most : undefined),
      avoid: this.#avoid,
      player: WINDOW,
    }
    return api.POST('/api/play', { body }).catch(() => undefined)
  }

  /** Plays from there: by default from the beginning, or a channel live. Who
      goes back on a channel says what was watched before. */
  start = (at?: number, audio?: number, before?: number) => {
    this.#set({ paused: false })
    return this.#load(at, audio, before)
  }

  /** The same, for who paused and did not ask to go on. */
  async #load(at?: number, audio?: number, before?: number) {
    const mine = ++this.#latest
    clearTimeout(this.#going?.soon)
    this.#going = undefined
    this.#moving = true
    // The old picture stops where it is while the new one is on its way, and the
    // server ends its stream.
    this.#video.pause()
    this.#hls?.stopLoad()
    const live = this.channel && at === undefined
    this.#set({
      waiting: true,
      trouble: undefined,
      missed: false,
      ended: false,
      live,
      time: at ?? (this.channel ? this.now() : 0),
    })
    const answer = await this.#ask(at, audio, before)
    if (mine !== this.#latest) {
      if (answer?.data) stop(answer.data.id)
      return
    }
    if (answer?.data) this.#show(answer.data)
    // Nothing was kept until now.
    else if (answer?.error?.reason === 'no-replay' && at! > this.now() - NOTHING_FOR) {
      await this.#load()
      if (this.#latest !== mine + 1) return
      this.#set({ missed: true })
      setTimeout(() => this.#set({ missed: false }), 8000)
    } else this.#set({ trouble: answer?.error ?? { reason: 'wrong' } })
  }

  #show(playing: Playing) {
    this.#hls?.destroy()
    this.#delay = playing.delay ?? this.#delay
    this.#moving = false
    const live = this.channel && playing.at == null
    this.#set({ playing, live })
    const gap = this.channel ? 0 : (playing.at ?? 0)
    this.#list = undefined
    this.#first = gap + playing.from
    const hls = new Hls({
      backBufferLength: 120,
      maxBufferLength: 60,
      ...(live
        ? { startPosition: -1, liveSyncDurationCount: 2, liveDurationInfinity: true }
        : {
            // Safari can fail to start at the very first moment of a picture.
            startPosition: this.#first + 0.05,
            // A list that still grows looks live to hls.js, which goes near its end
            // when the first picture is after the start: this is its beginning.
            liveSyncDurationCount: 1e6,
            pLoader: listLoader(gap) as unknown as HlsConfig['pLoader'],
          }),
    })
    this.#hls = hls
    this.#slowness = new Slowness(
      hls,
      () => receivedUntil(this.#video) - this.#video.currentTime,
      () => this.#ease(playing),
    )
    this.#starting = true
    this.#zero = undefined
    this.#behind = 0
    this.#settled = false
    // The end of what is received is the present, or was a moment ago: the
    // quickest answers tell best.
    if (live)
      hls.on(Hls.Events.LEVEL_UPDATED, (_, { details }) => {
        const zero = present() - details.edge
        if (this.#zero === undefined || zero < this.#zero || zero > this.#zero + 8) this.#zero = zero
      })
    if (!this.channel) {
      hls.on(Hls.Events.LEVEL_UPDATED, (_, { details }) => {
        this.#list = details
      })
      // All of it, and not only what was received.
      const { duration } = playing
      if (duration)
        hls.on(Hls.Events.MEDIA_ATTACHED, (_, { mediaSource }) => {
          if (mediaSource?.readyState === 'open') mediaSource.duration = duration
        })
    }
    // hls.js empties the element and fills it again when a part does not fit. That
    // stops it without a word: it starts once more, about where it was.
    let again = false
    hls.on(Hls.Events.MEDIA_DETACHING, () => {
      if (!this.#starting) this.#first = Math.max(0, this.#video.currentTime - 1)
      this.#starting = again = true
    })
    // The sound can start a little before the picture, and Safari waits for one.
    // The part that did not fit is left out: then it would wait for ever.
    hls.on(Hls.Events.FRAG_BUFFERED, () => {
      const v = this.#video
      if (this.#starting && (again || !v.seeking) && v.buffered.length > 0 && v.currentTime < v.buffered.start(0))
        v.currentTime = v.buffered.start(0) + 0.05
    })
    hls.on(Hls.Events.ERROR, (_, e) => {
      // "Not found" is the server saying that the stream failed. hls.js would
      // ask twice more, which takes three seconds.
      const over = e.details === Hls.ErrorDetails.LEVEL_LOAD_ERROR && e.response?.code === 404
      if (e.fatal || over) this.#repair(e.type === Hls.ErrorTypes.MEDIA_ERROR)
    })
    hls.loadSource(playing.address)
    hls.attachMedia(this.#video)
  }

  /** Plays once the element stands on the moment to start at: when Safari is
      moved while it starts, its time can stay still for ever. */
  #begin = () => {
    const v = this.#video
    if (!this.#starting || v.readyState < v.HAVE_CURRENT_DATA || v.seeking || v.currentTime < this.#first) return
    this.#starting = false
    this.#slowness?.jumped()
    if (!this.#state.paused) this.#play()
  }

  #play() {
    this.#set({ paused: false })
    // Some browsers want a press first.
    this.#video.play().catch((e: DOMException) => {
      if (e.name === 'NotAllowedError') this.#set({ paused: true, waiting: false })
    })
  }

  #repair(picture: boolean) {
    const playing = this.#state.playing
    // Another stream is on its way.
    if (this.#moving || !playing) return
    // Browsers give up on a broken hardware decoder after three failures.
    if (this.#failures++ >= 5) return this.#set({ trouble: { reason: picture ? 'unsupported' : 'unreachable' } })
    // The received video is still good for a new decoder, once.
    if (picture && this.#failures === 1) return this.#hls?.recoverMediaError()
    // The decoder can also break by itself, whatever it is given.
    if (!picture || this.#failures > 3) this.#avoid.push(playing.version)
    if (picture) void this.#load(this.#from(this.position()))
    else void this.#replace()
  }

  /** The network is too slow for this stream: a lower quality, unless a person
      chose this one. */
  #ease(playing: Playing) {
    const most = below(playing.quality, playing.qualities)
    if (!most || this.#moving || Playback.quality || this.wanted.version != null || playing !== this.#state.playing)
      return
    Playback.#slow = { most, until: performance.now() + SLOW_FOR }
    // Without a picture yet, there is nothing to go on from.
    if (this.#starting) void this.#load(this.#from(this.position()))
    else void this.#replace()
  }

  /** Gets another stream while what was received is still showing, and changes
      when that is over. */
  async #replace() {
    const v = this.#video
    const mine = ++this.#latest
    const over = () => mine !== this.#latest
    this.#hls?.stopLoad()
    const next = this.#from(Math.max(0, this.#origin() + receivedUntil(v) - 1))
    const playing = (await this.#ask(next))?.data
    // A live channel is behind already, so it changes at once.
    const until = !playing ? Infinity : playing.at != null ? playing.at + playing.from - this.#origin() : 0
    while (!over() && v.currentTime < until && receivedUntil(v) - v.currentTime > 0.3)
      await new Promise((done) => setTimeout(done, 100))
    if (over()) {
      if (playing) stop(playing.id)
      return
    }
    if (playing) this.#show(playing)
    // Perhaps it was only a bad moment: once more, now that nothing is left.
    else void this.#load(this.#from(this.position()))
  }

  /** Where this moment is in what was received, if it is there. */
  #received(moment: number) {
    if (this.#moving) return
    if (!this.channel)
      return this.#list && moment >= (this.#state.playing?.at ?? 0) && moment <= this.#list.edge ? moment : undefined
    const { seekable } = this.#video
    if (seekable.length === 0) return
    const inside = moment - this.#origin()
    if (inside >= seekable.start(0) && inside <= seekable.end(0)) return inside
  }

  /** Moves inside what was received, or asks for a stream from there, and plays.
      Close to the present is not live: that is `toLive`. */
  seek = (to: number) => {
    clearTimeout(this.#going?.soon)
    const from = this.#going?.from ?? this.position()
    this.#going = undefined
    const moment = Math.max(this.oldest(), Math.min(to, this.channel ? this.now() : this.#newest()))
    const inside = this.#received(moment)
    if (inside !== undefined) this.#move(inside)
    // Between what was received and the present, there is nothing.
    else if (this.channel && (!this.kept || (this.#state.live && moment > this.position()))) this.toLive()
    else
      void this.start(
        Math.min(moment, this.#newest()),
        this.#state.playing?.audio_playing ?? undefined,
        this.channel && to < from ? from : undefined,
      )
  }

  /** A few seconds back or forward. */
  jump = (by: number) => {
    const from = this.position()
    const past = this.channel && !this.#state.live
    // The step after the last one that is kept.
    if (past && by > 0 && from > this.#newest() - 2) return this.toLive()
    const to = Math.max(this.oldest(), Math.min(from + by, this.channel && !past ? Infinity : this.#newest()))
    if (this.#received(to) !== undefined || (this.channel && !past && by > 0)) return this.seek(to)
    this.#soon(from, to)
  }

  /** Goes there once nobody asks for another moment. */
  #soon(from: number, to: number) {
    clearTimeout(this.#going?.soon)
    this.#going = { from: this.#going?.from ?? from, to, soon: setTimeout(() => this.seek(to), PRESSES) }
    this.#set({ time: to })
  }

  #move(to: number) {
    this.#settled = true
    this.#video.currentTime = to
    this.#set({ time: this.#origin() + to, ended: false })
    if (this.#starting) this.#set({ paused: false })
    else this.#play()
  }

  video = () => this.#video

  toggle = () => {
    const v = this.#video
    const paused = !this.#state.paused
    this.#set({ paused })
    if (paused) return v.pause()
    // It plays once it is there.
    if (this.#changing()) return
    // Paused for longer than the server remembers.
    if (this.#state.live && v.seekable.length > 0 && v.currentTime < v.seekable.start(0))
      void this.start(this.#from(this.position()))
    else this.#play()
  }

  toLive = () => {
    clearTimeout(this.#going?.soon)
    this.#going = undefined
    const edge = this.#hls?.liveSyncPosition
    if (!this.#state.live || this.#moving || edge == null) return void this.start()
    this.#move(edge)
  }

  mute = () => {
    this.#video.muted = !this.#video.muted
  }

  /** After trouble: the same again. */
  retry = () => {
    this.#failures = 0
    void this.start(this.#state.live ? undefined : this.#state.time)
  }

  chooseQuality = (quality?: Quality) => {
    const changes = quality !== Playback.quality && quality !== this.#state.playing?.quality
    Playback.quality = quality
    if (changes) void this.#load(this.#from(this.position()))
  }

  /** For who sees something else than what should be on: another version of the
      same quality, in turn. It stays while this channel is watched. */
  chooseOther = () => {
    const { playing } = this.#state
    if (!playing) return
    const aside = new Set([...this.#avoid, playing.version])
    // All were seen: again from the first one.
    if (playing.versions.every((v) => aside.has(v)))
      for (const v of playing.versions) if (v !== playing.version) aside.delete(v)
    this.#avoid = [...aside]
    void this.#load(this.#from(this.position()))
  }

  chooseSound = (index: number) => {
    const { playing } = this.#state
    if (!playing || index === playing.audio_playing) return
    this.#sound = playing.audio.find((track) => track.index === index)?.language ?? undefined
    void this.#load(this.#from(this.position()), index)
  }
}

/** How far the picture was received without a gap. */
function receivedUntil(v: HTMLVideoElement): number {
  for (let i = 0; i < v.buffered.length; i++) {
    if (v.buffered.start(i) <= v.currentTime + 0.5 && v.currentTime <= v.buffered.end(i)) return v.buffered.end(i)
  }
  return v.currentTime
}
