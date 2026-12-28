package app.canapp.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import app.canapp.api.Account
import app.canapp.api.NewProfile
import app.canapp.api.Profile
import app.canapp.api.Refused
import app.canapp.data.Cache
import app.canapp.data.Queries
import app.canapp.data.Server
import java.io.IOException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Makes changes that need the password when it was not given lately. */
class Guard {
    /** Someone waits for the password: whether it was given. */
    var asking by mutableStateOf<CompletableDeferred<Boolean>?>(null)
        private set

    /** Nothing if the person prefers not to give it. */
    suspend fun <T : Any> run(change: suspend () -> T): T? {
        try {
            return change()
        } catch (e: Refused) {
            if (e.status != 403) throw e
        }
        val given = CompletableDeferred<Boolean>().also { asking = it }.await()
        asking = null
        return if (given) change() else null
    }
}

val LocalGuard = staticCompositionLocalOf { Guard() }

/** Who is in: the account of this device and the profile chosen on it. */
class Session(
    val account: Account,
    val profile: Profile,
    val server: Server,
    private val cache: Cache,
    private val guard: Guard,
    private val scope: CoroutineScope,
    /** Tells the person that something did not work. */
    private val failed: () -> Unit,
    /** Back to "Who is watching?". Only shared accounts ask. */
    val leave: () -> Unit,
) {
    fun favourite(id: String, keep: Boolean) = attempt {
        if (keep) server.keep(profile.id, id) else server.unkeep(profile.id, id)
        personalChanged()
    }

    /** Removes a title from what can be continued. */
    fun forget(id: String) = attempt {
        server.forget(profile.id, id)
        personalChanged()
    }

    fun change(change: (NewProfile) -> NewProfile) = attempt {
        guard.run { server.changeProfile(profile.id, change(profile.editable())) } ?: return@attempt
        // In another country, everything may be different.
        cache.changed()
    }

    /** What a profile watched or kept changed. */
    fun personalChanged() = cache.changed("home", "title", "channels")

    /** While a card is still being pressed, its page can already be on its way. */
    fun expect(id: String) {
        cache.expect(Queries.title(profile.id, id))
        if (id.startsWith("series:")) cache.expect(Queries.episodes(profile.id, id))
    }

    private fun attempt(change: suspend () -> Unit) {
        scope.launch {
            try {
                change()
            } catch (_: IOException) {
                failed()
            }
        }
    }
}

private fun Profile.editable() = NewProfile(child, colour, language, market, name, original)

val LocalSession = staticCompositionLocalOf<Session> { error("used before a profile is chosen") }
