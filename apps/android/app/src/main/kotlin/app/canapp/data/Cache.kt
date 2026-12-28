package app.canapp.data

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import app.canapp.api.Api
import app.canapp.api.Refused
import java.io.IOException
import kotlin.time.Duration
import kotlin.time.Duration.Companion.minutes
import kotlin.time.TimeSource
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Something to ask the server for. */
class Query<T>(
    /** What it is about, then for whom: "title 1 movie:tmdb:19". */
    val key: String,
    /** How long an answer is good enough. */
    val fresh: Duration = 5.minutes,
    /** When to ask again while someone looks, for what changes by itself. */
    val again: (T) -> Duration? = { null },
    val ask: suspend Api.() -> T,
)

/** Neither: on its way. An answer stays when the next one fails. */
data class Loaded<out T>(val value: T? = null, val error: IOException? = null) {
    val failed
        get() = value == null && error != null
}

/** What the server said, shared by all pages, so that going back shows at once what was there. Main thread only. */
class Cache(
    private val api: Api,
    private val scope: CoroutineScope,
    private val time: TimeSource.WithComparableMarks = TimeSource.Monotonic,
) {
    private inner class Entry<T>(val query: Query<T>) {
        val state = MutableStateFlow(Loaded<T>())
        /** Counts how often the answer was said to be out of date. */
        val changes = MutableStateFlow(0)
        var until = time.markNow()
        var asking: Job? = null

        fun ask(): Job {
            asking
                ?.takeIf { it.isActive }
                ?.let {
                    return it
                }
            val before = changes.value
            return scope
                .launch {
                    val answer = answer()
                    state.update { if (answer.error != null) it.copy(error = answer.error) else answer }
                    if (changes.value == before) until = time.markNow() + query.fresh
                }
                .also { asking = it }
        }

        private suspend fun answer(): Loaded<T> {
            var tries = 0
            while (true) {
                try {
                    return Loaded(query.ask(api))
                } catch (e: Refused) {
                    return Loaded(error = e)
                } catch (e: IOException) {
                    if (tries++ > 0) return Loaded(error = e)
                    delay(AGAIN_AFTER)
                }
            }
        }

        fun expire() {
            until = time.markNow()
            changes.update { it + 1 }
        }

        suspend fun look(): Nothing = changes.collectLatest {
            while (true) {
                if (until.hasPassedNow()) ask().join()
                // What was asked before a change does not know about it.
                if (until.hasPassedNow() && state.value.error == null) continue
                delay(state.value.value?.let(query.again) ?: return@collectLatest)
                until = time.markNow()
            }
        }
    }

    private val entries =
        object : LinkedHashMap<String, Entry<*>>(64, 0.75f, true) {
            override fun removeEldestEntry(eldest: Map.Entry<String, Entry<*>>) = size > KEPT
        }

    @Suppress("UNCHECKED_CAST")
    private fun <T> entry(query: Query<T>) = entries.getOrPut(query.key) { Entry(query) } as Entry<T>

    fun <T> state(query: Query<T>): StateFlow<Loaded<T>> = entry(query).state

    /** Keeps the answer up to date, as long as this runs. */
    suspend fun <T> look(query: Query<T>): Nothing = entry(query).look()

    /** Asks now, for what will be wanted soon. */
    fun <T> expect(query: Query<T>) {
        entry(query).run { if (until.hasPassedNow()) ask() }
    }

    fun <T> put(query: Query<T>, value: T) {
        entry(query).state.value = Loaded(value)
    }

    /** What is about these is out of date: who looks at it gets it again. */
    fun changed(vararg about: String) {
        for ((key, entry) in entries) if (key.substringBefore(' ') in about) entry.expire()
    }

    fun changed() = entries.values.forEach { it.expire() }

    /** This device now belongs to another account, or to none: nothing that was said before counts. */
    fun doorChanged() {
        entries.keys.retainAll { it == Queries.door.key }
        changed()
    }

    private companion object {
        const val KEPT = 200
        const val AGAIN_AFTER = 500L
    }
}

val LocalCache = staticCompositionLocalOf<Cache> { error("used before a server is known") }

/** The answer to a query, up to date while this is on the screen. */
@Composable
fun <T> watch(query: Query<T>): Loaded<T> {
    val cache = LocalCache.current
    val owner = LocalLifecycleOwner.current
    val state by remember(cache, query.key) { cache.state(query) }.collectAsState()
    LaunchedEffect(cache, query.key, owner) {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) { cache.look(query) }
    }
    return state
}
