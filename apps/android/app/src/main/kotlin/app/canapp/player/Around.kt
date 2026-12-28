package app.canapp.player

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import app.canapp.api.Channel
import app.canapp.api.Kind
import app.canapp.api.Programme
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.watch
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay

/** What is around the moment that is watched: its name, its neighbours. */
interface Around {
    val name: String
    val more: String?
    /** To the start of what is on, or of what was before for who is there already. */
    val restart: (() -> Unit)?
    /** To what follows, if it can be watched already. */
    val following: (() -> Unit)?
}

/** A picture can only start a few seconds before what was asked. */
private const val EARLY = 6

/** The programmes of a channel. */
class Days(private val playback: Playback, val programmes: List<Programme>, private val channel: String) : Around {
    private val index by derivedStateOf { programmes.indexOfLast { it.start <= playback.time + EARLY } }
    val programme by derivedStateOf { programmes.getOrNull(index)?.takeIf { playback.time < it.stop } }
    /** Whether the next one has begun. The time only counts in steps of a second. */
    private var second by mutableIntStateOf(0)
    private val next by derivedStateOf {
        second
        programmes.getOrNull(index + 1)?.takeIf { index >= 0 && it.start < playback.now() }
    }

    override val name
        get() = programme?.title ?: channel

    override val more
        get() = channel.takeIf { programme != null }

    override val restart
        get() =
            programme
                ?.takeIf { playback.kept > 0 }
                ?.let {
                    {
                        val before = programmes.getOrNull(index - 1).takeIf { _ -> playback.time - it.start < 15 }
                        playback.seek((before ?: it).start + 1.0)
                    }
                }

    override val following
        get() = next?.let { { playback.seek(it.start + 1.0) } }

    suspend fun count(): Nothing {
        while (true) {
            delay(1.seconds)
            second++
        }
    }
}

class Film(override val name: String, override val more: String?, next: Route.Watch?, change: (Route.Watch) -> Unit) :
    Around {
    override val restart = null
    override val following = next?.let { { change(it) } }
}

@Composable
fun rememberAround(theatre: Theatre): Around {
    val t = LocalWords.current
    val profile = LocalSession.current.profile.id
    val playback = theatre.playback
    val (title, season, number) = playback.wanted
    if (playback.channel) {
        val channel = theatre.channels.find { it.title.id == title.id }
        playback.kept = channel?.replayDays ?: 0
        val schedule = if (title.guide != null) watch(Queries.schedule(profile, title.id)).value else null
        val programmes = schedule?.programmes ?: listOfNotNull(channel?.now, channel?.next)
        val days = remember(playback, programmes) { Days(playback, programmes, title.name) }
        LaunchedEffect(days) { days.count() }
        return days
    }
    val episodes =
        if (title.kind == Kind.Series) watch(Queries.episodes(profile, title.id)).value?.episodes.orEmpty()
        else emptyList()
    return remember(playback, episodes) {
        val index = episodes.indexOfFirst { it.season == season && it.number == number }
        val more =
            episodes.getOrNull(index)?.let { listOfNotNull(t.place(season, number), it.name).joinToString(" : ") }
        val next = episodes.getOrNull(index + 1)?.takeIf { index >= 0 }
        Film(title.name, more, next?.let { Route.Watch(title, it.season, it.number) }, theatre::change)
    }
}

/** The channels one goes through with the keys of a remote: those about the same thing. */
@Composable
fun channelsBeside(route: Route.Watch): List<Channel> {
    if (route.title.kind != Kind.Live) return emptyList()
    val profile = LocalSession.current.profile
    return watch(Queries.channels(profile.id, route.title.market ?: profile.market, route.title.event)).value.orEmpty()
}
