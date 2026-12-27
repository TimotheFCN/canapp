import Hls, { type HlsConfig } from 'hls.js'
import { api, type Playing, type PlayRequest, type Quality, type Refusal } from '../api'

/** What this browser can show, without converting the picture. */
const CODECS = (() => {
  const can = (type: string) => Hls.getMediaSource()?.isTypeSupported(`video/mp4; codecs="${type}"`) ?? false
  const types = { h264: 'avc1.640028', hevc: 'hvc1.1.6.L120.B0', av1: 'av01.0.08M.08', vp9: 'vp09.00.40.08' }
  return Object.entries(types).filter(([, type]) => can(type)).map(([name]) => name)
})()

function screenQuality(): Quality {
  const lines = Math.min(screen.width, screen.height) * devicePixelRatio
  return lines > 1500 ? 'uhd' : lines > 800 ? 'fhd' : 'hd'
}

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

/** The server gives one stream to each window, so changing channel works even
    when the subscription allows only one. */
const WINDOW = Array.from(crypto.getRandomValues(new Uint32Array(4)), (n) => n.toString(36)).join('')

/** Sources write what they keep of a channel a little late. Closer to the present
    than that, the channel itself is shown. */
const KEPT_AFTER = 40
export const present = () => Date.now() / 1000

const stop = (id: string) => void fetch(`/api/stop/${id}`, { method: 'POST', keepalive: true })

export type Trouble = Refusal | { reason: 'wrong' }

/** What to play. `at` is a moment: in a film, seconds since the beginning; on a
    channel, Unix seconds, or nothing for what is on now. */
export type Wanted = Pick<PlayRequest, 'profile' | 'title' | 'season' | 'number' | 'version' | 'at'>

export interface State {
  playing?: Playing
  trouble?: Trouble
  waiting: boolean
  paused: boolean
  muted: boolean
  ended: boolean
  /** The moment of the picture. */
  time: number
  /** On a channel: what is on now, and not a past moment of it. */
  live: boolean
}

/** Plays one title in a video element: asks the server for a stream, moves in it,
    and gets another one when it fails. */
export class Playback {
  /** Chosen by the person, and kept from one channel or episode to the next. */
  static quality: Quality | undefined

  /** How many days of the channel the source keeps. */
  kept = 0
  #state: State
  #listeners = new Set<() => void>()
  #video!: HTMLVideoElement
  #hls: Hls | undefined
  /** The number of the latest request: earlier ones are dropped. */
  #latest = 0
  /** The picture stands still until the new one is there. */
  #moving = true
  /** Paused by the person, and not by a fault. */
  #held = false
  #failures = 0
  /** Versions that failed here. */
  #avoid: number[] = []
  /** The language chosen by the person. */
  #sound: string | undefined

  constructor(readonly channel: boolean, readonly wanted: Wanted) {
    const live = channel && wanted.at == null
    this.#state = { waiting: true, paused: false, muted: false, ended: false, live, time: wanted.at ?? (channel ? present() : 0) }
  }

  get = () => this.#state
  subscribe = (listener: () => void) => {
    this.#listeners.add(listener)
    return () => { this.#listeners.delete(listener) }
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
    on('pause', () => this.#set({ paused: true }))
    on('waiting', () => this.#set({ waiting: true }))
    on('playing', () => this.#set({ waiting: false }))
    on('canplay', () => this.#set({ waiting: false }))
    on('volumechange', () => this.#set({ muted: video.muted }))
    on('timeupdate', () => { if (!this.#moving) this.#set({ time: this.position() }) })
    on('ended', () => { if (this.channel) void this.start(this.#here()); else this.#set({ ended: true }) })
    // Some browsers only start after a press.
    on('loadeddata', () => { if (!this.#held) video.play().catch(() => this.#set({ paused: true, waiting: false })) })
    // hls.js says nothing when the browser's decoder gives up.
    on('error', () => { if (video.error?.code === MediaError.MEDIA_ERR_DECODE) this.#repair(true) })
    const leave = () => { if (this.#state.playing) stop(this.#state.playing.id) }
    window.addEventListener('pagehide', leave, over)
    const calm = setInterval(() => { if (!video.paused) this.#failures = 0 }, 60_000)
    void this.start(this.wanted.at ?? undefined)
    return () => {
      this.#latest++
      // Without a stream, the element forgets where it was.
      this.#set({ time: this.position() })
      this.#moving = true
      over.abort()
      clearInterval(calm)
      this.#hls?.destroy()
      leave()
    }
  }

  /** The moment at which the video element counts zero. Live, that moves, but its
      end is always the present. */
  #origin() {
    const { playing, time } = this.#state
    if (!playing) return time
    return playing.at ?? present() - (this.#hls?.liveSyncPosition ?? this.#video.currentTime)
  }

  position = () => {
    if (this.#moving) return this.#state.time
    const at = this.#origin() + (this.#video?.currentTime ?? 0)
    return this.#state.live ? Math.min(at, present()) : at
  }

  /** Where to go on with another stream. */
  #here() {
    const at = this.position()
    return this.channel && (!this.kept || at > present() - KEPT_AFTER) ? undefined : at
  }

  #ask(at?: number, audio?: number) {
    const body: PlayRequest = {
      ...this.wanted, at: at === undefined ? undefined : Math.floor(at), audio, sound: this.#sound, quality: Playback.quality,
      codecs: CODECS, screen: screenQuality(), avoid: this.#avoid, player: WINDOW,
    }
    return api.POST('/api/play', { body }).catch(() => undefined)
  }

  /** Plays from there: by default from the beginning, or a channel live. */
  start = async (at?: number, audio?: number) => {
    const mine = ++this.#latest
    this.#moving = true
    this.#held = false
    // The old picture stops where it is while the new one is on its way, and the
    // server ends its stream.
    this.#video.pause()
    this.#hls?.stopLoad()
    const live = this.channel && at === undefined
    this.#set({ waiting: true, trouble: undefined, ended: false, live, time: at ?? (this.channel ? present() : 0) })
    const answer = await this.#ask(at, audio)
    if (mine !== this.#latest) return void (answer?.data && stop(answer.data.id))
    if (answer?.data) this.#show(answer.data)
    else this.#set({ trouble: answer?.error ?? { reason: 'wrong' } })
  }

  #show(playing: Playing) {
    this.#hls?.destroy()
    this.#moving = false
    const live = this.channel && playing.at == null
    this.#set({ playing, live })
    const hls = new Hls({
      startPosition: live ? -1 : 0, liveSyncDurationCount: 2, backBufferLength: 120, maxBufferLength: 60,
      ...(!live && { pLoader: EagerLoader as unknown as HlsConfig['pLoader'] }),
    })
    this.#hls = hls
    hls.on(Hls.Events.ERROR, (_, e) => {
      // "Not found" is the server saying that the stream failed. hls.js would
      // ask twice more, which takes three seconds.
      const over = e.details === Hls.ErrorDetails.LEVEL_LOAD_ERROR && e.response?.code === 404
      if (e.fatal || over) this.#repair(e.type === Hls.ErrorTypes.MEDIA_ERROR)
    })
    hls.loadSource(playing.address)
    hls.attachMedia(this.#video)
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
    if (picture) void this.start(this.#state.live ? undefined : this.position())
    else void this.#replace(playing)
  }

  /** Gets another stream while what was received is still showing, and changes
      when that is over. */
  async #replace(old: Playing) {
    const v = this.#video
    const mine = ++this.#latest
    const over = () => mine !== this.#latest
    const { live } = this.#state
    this.#hls?.stopLoad()
    const end = this.#origin() + receivedUntil(v)
    // What a source keeps can end just before the present.
    const next = live || (this.channel && end > present() - KEPT_AFTER) ? undefined : Math.max(0, end - 1)
    const answer = await this.#ask(next)
    const playing = answer?.data
    // A channel is behind already, so it changes at once.
    const until = playing && (live ? 0 : playing.at != null && old.at != null ? playing.at - old.at : Infinity)
    while (!over() && v.currentTime < (until ?? Infinity) && receivedUntil(v) - v.currentTime > 0.3) await new Promise((done) => setTimeout(done, 100))
    if (over()) return void (playing && stop(playing.id))
    if (playing) this.#show(playing)
    // Perhaps it was only a bad moment: once more, now that nothing is left.
    else void this.start(live ? undefined : this.position())
  }

  /** Moves inside what was received, or asks for a stream from there. */
  seek = (to: number) => {
    const v = this.#video
    const { playing, live } = this.#state
    const now = present()
    if (this.channel && !live && to > now - KEPT_AFTER) return void this.start()
    const inside = Math.max(0, Math.min(to, this.channel ? now : (playing?.duration ?? Infinity) - 3)) - this.#origin()
    const [first, last] = v.seekable.length > 0 && !this.#moving ? [v.seekable.start(0), v.seekable.end(0)] : [0, -1]
    if (inside >= first && inside <= last) return this.#jump(inside)
    // Nobody has what came before.
    if (this.channel && !this.kept) return this.#jump(first + 1)
    const oldest = this.channel ? now - this.kept * 86400 + 300 : 0
    const latest = this.channel ? now - KEPT_AFTER : (playing?.duration ?? Infinity) - 3
    void this.start(Math.max(oldest, Math.min(to, latest)), playing?.audio_playing ?? undefined)
  }

  #jump(to: number) {
    this.#video.currentTime = to
    this.#set({ time: this.position(), ended: false })
  }

  toggle = () => {
    const v = this.#video
    this.#held = !v.paused
    if (!v.paused) return v.pause()
    // Paused for longer than the server remembers.
    if (this.#state.live && v.seekable.length > 0 && v.currentTime < v.seekable.start(0)) void this.start(this.#here())
    else void v.play().catch(() => {})
  }

  toLive = () => {
    this.seek(present())
    if (this.#video.paused) this.toggle()
  }

  mute = () => { this.#video.muted = !this.#video.muted }

  /** After trouble: the same again. */
  retry = () => {
    this.#failures = 0
    void this.start(this.#state.live ? undefined : this.#state.time)
  }

  chooseQuality = (quality?: Quality) => {
    const changes = quality !== Playback.quality && quality !== this.#state.playing?.quality
    Playback.quality = quality
    if (changes) void this.start(this.#here())
  }

  chooseSound = (index: number) => {
    const { playing } = this.#state
    if (!playing || index === playing.audio_playing) return
    this.#sound = playing.audio.find((track) => track.index === index)?.language ?? undefined
    void this.start(this.#here(), index)
  }
}

/** How far the picture was received without a gap. */
function receivedUntil(v: HTMLVideoElement): number {
  for (let i = 0; i < v.buffered.length; i++) {
    if (v.buffered.start(i) <= v.currentTime + 0.5 && v.currentTime <= v.buffered.end(i)) return v.buffered.end(i)
  }
  return v.currentTime
}
