package app.canapp.player

import app.canapp.api.Quality
import kotlin.time.ComparableTimeMark
import kotlin.time.Duration
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlin.time.TimeSource

/** Best first. Below, a slow network is not the only thing one sees. */
private val STEPS = listOf(Quality.Uhd, Quality.Fhd, Quality.Hd)

fun lowest(vararg all: Quality?) = STEPS.findLast { it in all }

/** The best of these that is less than this one. */
fun below(quality: Quality, qualities: List<Quality>) =
    if (quality !in STEPS) null else STEPS.drop(STEPS.indexOf(quality) + 1).find { it in qualities }

/** Watches one stream, and says once that the network is too slow for it. */
class Slowness(
    private val time: TimeSource.WithComparableMarks = TimeSource.Monotonic,
    /** How much is ready to be watched. */
    private val ahead: () -> Duration,
    private val tell: () -> Unit,
) {
    private class Part(val length: Duration) {
        /** For how long it was seen to come. Counted, because a device can sleep meanwhile. */
        var seconds = 0
    }

    private var late = 0
    private var coming: Part? = null
    private var stopped = emptyList<ComparableTimeMark>()
    private var jumped: ComparableTimeMark = time.markNow()
    private var told = false

    fun asked(length: Duration) {
        coming = Part(length)
    }

    fun gaveUp() {
        coming = null
    }

    fun received(length: Duration, took: Duration) {
        coming = null
        late = if (took > length && ahead() < ENOUGH) late + 1 else 0
        if (late >= LATE_PARTS) say()
    }

    /** Every second. */
    fun tick() {
        val part = coming ?: return
        if (++part.seconds > maxOf(LONGEST, part.length * 2).inWholeSeconds && ahead() < ENOUGH) say()
    }

    /** The picture also stops after a jump. */
    fun jumped() {
        jumped = time.markNow()
        coming = null
        late = 0
    }

    /** The picture stands still, because nothing is ready. */
    fun stopped() {
        if (jumped.elapsedNow() < AFTER_JUMP) return
        stopped = stopped.filter { it.elapsedNow() < WITHIN } + time.markNow()
        if (stopped.size >= STOPS) say()
    }

    private fun say() {
        if (told) return
        told = true
        tell()
    }

    private companion object {
        /** Parts in a row that took longer to come than to watch. */
        const val LATE_PARTS = 3
        /** Ready, with which a slow part does not matter. */
        val ENOUGH = 10.seconds
        /** Of one part that does not come. */
        val LONGEST = 6.seconds
        /** A source that breaks stops the picture once, and the server notices. */
        const val STOPS = 3
        val WITHIN = 2.minutes
        val AFTER_JUMP = 5.seconds
    }
}
