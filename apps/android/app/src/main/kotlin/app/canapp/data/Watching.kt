package app.canapp.data

import app.canapp.api.EpisodeCard
import app.canapp.api.Programme
import app.canapp.api.Watch

/** Only the credits are left. */
val Watch.finished
    get() = duration > 0 && position >= duration * 0.93

val Watch.share
    get() = if (finished) 1f else position / duration.coerceAtLeast(1).toFloat()

val Watch.minutesLeft
    get() = (duration - position + 59) / 60

/** An episode, and where to start in it. */
data class UpNext(val episode: EpisodeCard, val at: Int)

/** The episode someone should press "Watch" for. */
fun upNext(episodes: List<EpisodeCard>, watched: List<Watch>): UpNext? {
    val seen = watched.associateBy { it.season to it.number }
    val last = episodes.indexOfLast { it.season to it.number in seen }
    val current = episodes.getOrNull(last)
    val watch = current?.let { seen[it.season to it.number] }
    if (watch != null && !watch.finished) return UpNext(current, watch.position)
    // Extras are not where a series starts, and after its end it starts again.
    val first = episodes.firstOrNull { it.season > 0 } ?: episodes.firstOrNull()
    return (episodes.getOrNull(last + 1).takeIf { last >= 0 } ?: first)?.let { UpNext(it, 0) }
}

/** Extras last. */
fun seasonsOf(episodes: List<EpisodeCard>): List<Int> =
    episodes.map { it.season }.distinct().sortedBy { if (it == 0) Int.MAX_VALUE else it }

enum class When {
    Over,
    On,
    Coming,
}

fun Programme.at(now: Double) = if (start > now) When.Coming else if (now < stop) When.On else When.Over

/** Whether its channel, which keeps [days], still has its beginning. */
fun Programme.kept(days: Long, now: Double) = start <= now && start > now - days * 86_400
