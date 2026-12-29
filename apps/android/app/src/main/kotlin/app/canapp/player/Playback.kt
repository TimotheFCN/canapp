package app.canapp.player

import androidx.annotation.OptIn
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.analytics.AnalyticsListener
import androidx.media3.exoplayer.source.LoadEventInfo
import androidx.media3.exoplayer.source.MediaLoadData
import app.canapp.api.Kind
import app.canapp.api.Playing
import app.canapp.api.Progress
import app.canapp.api.Quality
import app.canapp.api.Refusal
import app.canapp.api.Refused
import app.canapp.api.Request
import app.canapp.api.json
import app.canapp.app.Route
import app.canapp.app.Session
import app.canapp.data.Clock
import java.io.IOException
import kotlin.math.ceil
import kotlin.time.ComparableTimeMark
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlin.time.TimeSource
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.plus
import kotlinx.serialization.SerializationException
import okhttp3.OkHttpClient

/** Why nothing plays. Without a reason, something went wrong. */
data class Trouble(val why: Refusal? = null)

/** What a person chose, or the network imposed, kept from one title to the next while the app runs. */
class Habits(val player: String) {
    /** Chosen by the person. */
    var quality by mutableStateOf<Quality?>(null)
    /** The most that the network can bring, if it was too slow for more. */
    var slow: Quality? = null
        get() = field.takeIf { slowSince?.elapsedNow()?.let { it < SLOW_FOR } == true }
        set(value) {
            field = value
            slowSince = TimeSource.Monotonic.markNow()
        }

    private var slowSince: ComparableTimeMark? = null

    private companion object {
        /** How long a network that was too slow is not tried again. */
        val SLOW_FOR = 30.minutes
    }
}

/**
 * Plays one title: asks the server for a stream, moves in it, and gets another one when it fails. Main thread only.
 *
 * A moment is, in a film, seconds since the beginning; on a channel, Unix seconds. The player counts from the start of
 * the stream it was given.
 */
@OptIn(UnstableApi::class)
class Playback(
    private val player: ExoPlayer,
    private val session: Session,
    private val http: OkHttpClient,
    private val device: Device,
    private val habits: Habits,
    /** Longer than this title is on: some things are said after that. */
    private val after: CoroutineScope,
    val wanted: Route.Watch,
) {
    val channel = wanted.title.kind == Kind.Live
    /** How many days of the channel the source keeps. */
    var kept = 0L

    var playing by mutableStateOf<Playing?>(null)
        private set

    var trouble by mutableStateOf<Trouble?>(null)
        private set

    var waiting by mutableStateOf(true)
        private set

    /** Wished by the person, never what the player does while it changes stream. */
    var paused by mutableStateOf(false)
        private set

    var ended by mutableStateOf(false)
        private set

    /** The moment of the picture. */
    var time by mutableDoubleStateOf(wanted.at?.toDouble() ?: if (channel) Clock.present() else 0.0)
        private set

    /** A channel went back to live, because what was asked was not kept. */
    var missed by mutableStateOf(false)
        private set

    /** On a channel: the stream of what is on now, even if a person went back in it a little. */
    var live by mutableStateOf(channel && wanted.at == null)
        private set

    /** There was a first picture. */
    var begun by mutableStateOf(false)
        private set

    /** Chosen by the person, instead of the best one. */
    val quality
        get() = habits.quality

    private val server = session.server
    private val scope = after + SupervisorJob(after.coroutineContext[Job])
    private val window = Timeline.Window()
    private var slowness: Slowness? = null
    /** The request on its way, or the wait for the end of what is still showing. */
    private var work: Job? = null
    /** The picture stands still until the new stream is there. */
    private var moving = true
    /** The new stream was not played yet. */
    private var starting = false
    /** Where the presses on a button lead, until they are over. */
    private var going: Going? = null
    /** Live: the moment at which the player counts zero. */
    private var zero: Double? = null
    /** Live: how far behind the player starts. Sources first send what they have. */
    private var behind = 0.0
    /** Live: where the player was at first, until how far behind it stays is known. */
    private var settling: Double? = null
    /** How long a channel takes to arrive, once the server knows. */
    private var delay = 0.0
    private var failures = 0
    /** Versions that failed here, or that the person set aside. */
    private var avoid = emptySet<Long>()
    /** The language chosen by the person. */
    private var sound: String? = null
    /** Paused for longer than the server remembers. */
    private var lapsed = false
    private var saved = -1
    private var left = false

    private class Going(val from: Double, val to: Double, val soon: Job)

    private val listener =
        object : Player.Listener {
            override fun onPlayWhenReadyChanged(ready: Boolean, reason: Int) {
                paused = !ready
                if (paused) settling = null
            }

            override fun onPlaybackStateChanged(state: Int) {
                if (moving) return
                when (state) {
                    Player.STATE_READY -> {
                        waiting = false
                        if (!starting) return
                        starting = false
                        slowness?.jumped()
                        // The stream can start a little before what was asked.
                        time = position()
                    }
                    Player.STATE_BUFFERING -> {
                        if (!starting && !paused) slowness?.stopped()
                        waiting = true
                    }
                    Player.STATE_ENDED -> over()
                    Player.STATE_IDLE -> Unit
                }
            }

            override fun onRenderedFirstFrame() {
                if (!moving) begun = true
            }

            // The end of what is received is the present, or was a moment ago: the quickest answers tell best.
            override fun onTimelineChanged(timeline: Timeline, reason: Int) {
                if (!live || moving) return
                val list = received() ?: return
                val zero = Clock.present() - list.endInclusive
                this@Playback.zero = this@Playback.zero?.takeIf { zero >= it && zero <= it + 8 } ?: zero
            }

            override fun onPlayerError(error: PlaybackException) {
                if (moving) return
                waiting = !paused
                if (error.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) {
                    if (paused) lapsed = true else load(from(position()))
                } else repair(picture = error.errorCode in 4000..5999)
            }
        }

    private val loads =
        object : AnalyticsListener {
            override fun onLoadStarted(
                e: AnalyticsListener.EventTime,
                load: LoadEventInfo,
                media: MediaLoadData,
                n: Int,
            ) {
                media.length?.let { slowness?.asked(it) }
            }

            override fun onLoadCompleted(e: AnalyticsListener.EventTime, load: LoadEventInfo, media: MediaLoadData) {
                media.length?.let { slowness?.received(it, load.loadDurationMs.milliseconds) }
            }

            override fun onLoadCanceled(e: AnalyticsListener.EventTime, load: LoadEventInfo, media: MediaLoadData) {
                if (media.length != null) slowness?.gaveUp()
            }

            override fun onLoadError(
                e: AnalyticsListener.EventTime,
                load: LoadEventInfo,
                media: MediaLoadData,
                error: IOException,
                canceled: Boolean,
            ) {
                // What was received can still be watched while another stream is asked for.
                if (isOver(error) && !moving && "${load.uri}".contains(playing?.id ?: return)) repair(picture = false)
            }
        }

    private val MediaLoadData.length: Duration?
        get() = (mediaEndTimeMs - mediaStartTimeMs).milliseconds.takeIf { dataType == C.DATA_TYPE_MEDIA }

    init {
        player.addListener(listener)
        player.addAnalyticsListener(loads)
        start(wanted.at?.toDouble())
        scope.launch {
            var ticks = 0
            while (true) {
                delay(TICK)
                tick(++ticks)
            }
        }
    }

    private fun tick(count: Int) {
        if (!changing && !paused && going == null) {
            time = position()
            if (live) settle()
        }
        if (count % (1.seconds / TICK).toInt() == 0) slowness?.tick()
        if (count % (10.seconds / TICK).toInt() == 0) save()
        if (count % (1.minutes / TICK).toInt() == 0 && player.isPlaying) failures = 0
    }

    private fun settle() {
        val from = settling ?: return
        behind = minOf(now() - time, BEHIND)
        if (element() - from > SETTLES_WITHIN) settling = null
    }

    /** This title is left, or the app: the server ends the stream. */
    fun close() {
        leave()
        player.removeListener(listener)
        player.removeAnalyticsListener(loads)
        scope.cancel()
    }

    /** Nobody looks: nothing is kept open meanwhile. */
    fun leave() {
        if (left) return
        left = true
        if (!moving) time = position()
        going?.soon?.cancel()
        going = null
        work?.cancel()
        save(over = true)
        moving = true
        player.stop()
        playing?.let { stop(it) }
    }

    /** They look again. */
    fun back() {
        if (!left) return
        left = false
        load(if (live) null else time)
    }

    private fun stop(playing: Playing) {
        after.launch {
            try {
                server.stop(playing.id)
            } catch (_: IOException) {
                // The server notices by itself that nobody watches.
            }
        }
    }

    /** Remembers how far this person got in a film or an episode. */
    private fun save(over: Boolean = false) {
        val playing = playing ?: return
        val length = playing.duration ?: return
        if (moving) return
        val at = position().toInt()
        if (at < 15) return
        if (at != saved) {
            saved = at
            val progress =
                Progress(
                    profile = session.profile.id,
                    title = wanted.title.id,
                    version = playing.version,
                    season = wanted.season,
                    number = wanted.number,
                    position = at.coerceAtMost(length),
                    duration = length,
                )
            after.launch {
                try {
                    server.progress(progress)
                    if (over) session.personalChanged()
                } catch (_: IOException) {
                    // The next one follows.
                }
            }
        } else if (over) session.personalChanged()
    }

    /** On a channel: the moment of what arrives live now. */
    fun now() = Clock.present() - delay

    /** Whether someone at this moment watches live, as far as a player can. */
    fun isLive(at: Double) = channel && live && now() - at < LATE + maxOf(behind, LIVE_BEHIND.toDouble())

    /** The player has no picture of its own yet, or not the right one. */
    private val changing
        get() = moving || starting

    /** The moment at which the player counts zero. */
    private fun origin(): Double {
        val at = playing?.at
        return when {
            at != null -> at
            channel -> (zero ?: (Clock.present() - element())) - delay
            else -> 0.0
        }
    }

    private fun list() =
        player.currentTimeline.takeIf { !it.isEmpty }?.getWindow(0, window)?.takeIf { !it.isPlaceholder }

    /** Where the player is, in its own time. */
    private fun element() = ((list()?.positionInFirstPeriodMs ?: 0) + player.currentPosition) / 1000.0

    /** From where to where the stream was received, in the time of the player. */
    private fun received() =
        list()?.let { it.positionInFirstPeriodMs / 1000.0..(it.positionInFirstPeriodMs + it.durationMs) / 1000.0 }

    fun position(): Double {
        going?.let {
            return it.to
        }
        if (changing) return time
        val at = origin() + element()
        return if (channel) minOf(at, now()) else at
    }

    /** The first moment that can be watched. */
    fun oldest(): Double {
        if (!channel) return 0.0
        if (kept > 0) return now() - kept * 86_400 + 300
        val list = if (moving) null else received()
        return if (list == null) now() else origin() + list.start + 1
    }

    /** The last one, apart from the live stream. */
    private fun newest() =
        if (channel) minOf(now(), Clock.present() - KEPT_AFTER)
        else (playing?.duration?.toDouble() ?: Double.MAX_VALUE) - 3

    /**
     * What to ask for to go on from there with another stream: who watches live stays there, and who does not is never
     * brought there.
     */
    private fun from(at: Double) = if (channel && (kept == 0L || isLive(at))) null else minOf(at, newest())

    private class Answer(val playing: Playing? = null, val trouble: Trouble? = null)

    private suspend fun ask(at: Double?, audio: Int? = null, before: Double? = null): Answer {
        val request =
            Request(
                at = at?.toLong(),
                audio = audio,
                avoid = avoid.toList(),
                before = before,
                codecs = device.codecs,
                // Counted back from live, or a moment that was chosen by its time.
                delay = delay.takeIf { at != null && live },
                number = wanted.number.takeIf { wanted.title.kind == Kind.Series },
                player = habits.player,
                profile = session.profile.id,
                quality = habits.quality,
                screen = lowest(device.screen, habits.slow),
                season = wanted.season.takeIf { wanted.title.kind == Kind.Series },
                sound = sound,
                title = wanted.title.id,
                version = wanted.version,
            )
        // Not cancelled with who waits: a stream that nobody wants any more must be ended.
        val asked = after.async { answer(request) }
        try {
            return asked.await()
        } catch (e: CancellationException) {
            after.launch { asked.await().playing?.let(::stop) }
            throw e
        }
    }

    private suspend fun answer(request: Request) =
        try {
            Answer(server.play(request))
        } catch (e: Refused) {
            Answer(trouble = Trouble(refusal(e.body)))
        } catch (_: IOException) {
            Answer(trouble = Trouble())
        }

    private fun refusal(body: String) =
        try {
            json.decodeFromString<Refusal>(body)
        } catch (_: SerializationException) {
            null
        }

    /**
     * Plays from there: by default from the beginning, or a channel live. Who goes back on a channel says what was
     * watched before.
     */
    private fun start(at: Double?, audio: Int? = null, before: Double? = null) {
        player.playWhenReady = true
        paused = false
        load(at, audio, before)
    }

    /** The same, for who paused and did not ask to go on. */
    private fun load(at: Double?, audio: Int? = null, before: Double? = null) {
        going?.soon?.cancel()
        going = null
        moving = true
        lapsed = false
        // The old picture stays where it is while the new one is on its way.
        player.stop()
        waiting = true
        trouble = null
        missed = false
        ended = false
        live = channel && at == null
        time = at ?: if (channel) now() else 0.0
        work?.cancel()
        work = scope.launch {
            val answer = ask(at, audio, before)
            if (answer.playing != null) show(answer.playing)
            // Nothing was kept until now.
            else if (answer.trouble?.why == Refusal.NoReplay && at != null && at > now() - NOTHING_FOR) insteadLive()
            else trouble = answer.trouble
        }
    }

    private fun insteadLive() {
        load(null)
        missed = true
        scope.launch {
            delay(MISSED_FOR)
            missed = false
        }
    }

    private fun show(playing: Playing) {
        delay = playing.delay ?: delay
        this.playing = playing
        live = channel && playing.at == null
        zero = null
        behind = 0.0
        settling = 0.0.takeIf { live }
        slowness = Slowness(ahead = { player.totalBufferedDuration.milliseconds }) { ease(playing) }
        moving = false
        starting = true
        val stream = streamOf(server.url(playing.address), live, http)
        if (live) player.setMediaSource(stream) else player.setMediaSource(stream, (playing.from * 1000).toLong())
        player.prepare()
    }

    private fun over() {
        if (!channel) {
            time = position()
            ended = true
            return
        }
        // What is kept ends just before the present, after three hours, or where the channel was started again. The
        // next
        // file starts at a whole minute.
        val at = ceil(position() / 60) * 60
        load(at.takeIf { it <= newest() })
    }

    private fun repair(picture: Boolean) {
        val playing = playing ?: return
        // Another stream is on its way.
        if (moving || work?.isActive == true) return
        if (failures++ >= MOST_FAILURES) {
            trouble = Trouble(if (picture) Refusal.Unsupported else Refusal.Unreachable)
            return
        }
        // What was received is still good for a new decoder, once.
        if (picture && failures == 1) return player.prepare()
        // The decoder can also break by itself, whatever it is given.
        if (!picture || failures > 3) avoid += playing.version
        if (picture) load(from(position())) else replace()
    }

    /** The network is too slow for this stream: a lower quality, unless a person chose this one. */
    private fun ease(playing: Playing) {
        val most = below(playing.quality, playing.qualities) ?: return
        if (moving || habits.quality != null || wanted.version != null || playing !== this.playing) return
        habits.slow = most
        // Without a picture yet, there is nothing to go on from.
        if (starting) load(from(position())) else replace()
    }

    /** Gets another stream while what was received is still showing, and changes when that is over. */
    private fun replace() {
        work?.cancel()
        work = scope.launch {
            val next = from(maxOf(0.0, origin() + element() + ahead() - 1))
            val playing = ask(next).playing
            // Perhaps it was only a bad moment: once more, when nothing is left.
            val until = if (playing == null) Double.MAX_VALUE else playing.at?.let { it + playing.from - origin() }
            try {
                // A live channel is behind already, so it changes at once.
                while (until != null && element() < until && ahead() > 0.3) delay(100.milliseconds)
            } catch (e: CancellationException) {
                playing?.let(::stop)
                throw e
            }
            if (playing != null) show(playing) else load(from(position()))
        }
    }

    /** How many seconds are ready to be watched. Nothing plays any more after an error. */
    private fun ahead() = if (player.playbackState == Player.STATE_IDLE) 0.0 else player.totalBufferedDuration / 1000.0

    /** Where the player finds this moment in what was received, if it is there. */
    private fun placeOf(moment: Double): Long? {
        if (moving || player.playbackState == Player.STATE_IDLE) return null
        val list = received() ?: return null
        val inside = moment - origin()
        return ((inside - list.start) * 1000).toLong().takeIf { inside in list }
    }

    /**
     * Moves inside what was received, or asks for a stream from there, and plays. Close to the present is not live:
     * that is [toLive].
     */
    fun seek(to: Double) {
        going?.soon?.cancel()
        val before = going?.from ?: position()
        going = null
        val moment = to.coerceAtMost(if (channel) now() else newest()).coerceAtLeast(oldest())
        val place = placeOf(moment)
        when {
            place != null -> move(moment, place)
            // Between what was received and the present, there is nothing.
            channel && (kept == 0L || (live && moment > position())) -> toLive()
            else -> start(minOf(moment, newest()), playing?.audioPlaying, before.takeIf { channel && to < it })
        }
    }

    /** A few seconds back or forward. [more]: others follow at once, because the key is held. */
    fun jump(by: Int, more: Boolean = false) {
        val here = position()
        val past = channel && !live
        // The step after the last one that is kept.
        if (past && by > 0 && here > newest() - 2) return toLive()
        val to = (here + by).coerceAtMost(if (channel && !past) now() else newest()).coerceAtLeast(oldest())
        if (!more && (placeOf(to) != null || (channel && !past && by > 0))) return seek(to)
        // Several presses in a row are one jump.
        going?.soon?.cancel()
        val soon = scope.launch {
            delay(PRESSES)
            seek(to)
        }
        going = Going(going?.from ?: here, to, soon)
        time = to
    }

    private fun move(moment: Double, place: Long) {
        settling = null
        ended = false
        time = moment
        slowness?.jumped()
        player.seekTo(place)
        play()
    }

    private fun play() {
        player.playWhenReady = true
        if (lapsed) load(from(position()))
    }

    fun toggle() {
        if (paused) play() else player.playWhenReady = false
    }

    fun toLive() {
        going?.soon?.cancel()
        going = null
        if (!live || moving || received() == null) return start(null)
        player.seekToDefaultPosition()
        time = origin() + element()
        slowness?.jumped()
        play()
    }

    /** After trouble: the same again. */
    fun retry() {
        failures = 0
        start(if (live) null else time)
    }

    fun chooseQuality(quality: Quality?) {
        val changes = quality != habits.quality && quality != playing?.quality
        habits.quality = quality
        if (changes) load(from(position()))
    }

    /**
     * For who sees something else than what should be on: another version of the same quality, in turn. It stays while
     * this channel is watched.
     */
    fun chooseOther() {
        val playing = playing ?: return
        val aside = avoid + playing.version
        // All were seen: again from the first one.
        avoid = if (playing.versions.all { it in aside }) aside - playing.versions.toSet() + playing.version else aside
        load(from(position()))
    }

    fun chooseSound(index: Int) {
        val playing = playing ?: return
        if (index == playing.audioPlaying) return
        sound = playing.audio.find { it.index == index }?.language
        load(from(position()), index)
    }

    private companion object {
        val TICK = 250.milliseconds
        /** Sources write what they keep of a channel a little late. */
        const val KEPT_AFTER = 40
        /** On a channel, a source that kept nothing for so long is left for live. */
        const val NOTHING_FOR = 15 * 60
        /** Seconds, and the most that is still called live. */
        const val SETTLES_WITHIN = 8
        const val BEHIND = 40.0
        /** Not live any more, on top of what the player keeps ready. */
        const val LATE = 8
        const val MOST_FAILURES = 5
        val PRESSES = 400.milliseconds
        val MISSED_FOR = 10.seconds
    }
}
