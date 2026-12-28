package app.canapp.app

import android.widget.Toast
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import app.canapp.Canapp
import app.canapp.R
import app.canapp.api.Account
import app.canapp.api.DoorState
import app.canapp.api.Profile
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.Words
import app.canapp.data.watch
import app.canapp.pages.AskPassword
import app.canapp.pages.FindServer
import app.canapp.pages.FirstProfile
import app.canapp.pages.SignIn
import app.canapp.pages.WhoIsWatching
import app.canapp.ui.Button
import app.canapp.ui.LitBy
import app.canapp.ui.LocalImages
import app.canapp.ui.LocalPageFocus
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Message
import app.canapp.ui.Room
import app.canapp.ui.Shape
import app.canapp.ui.Tint
import app.canapp.ui.place
import app.canapp.ui.rememberPageFocus
import java.io.IOException
import kotlinx.coroutines.launch

val LocalCanapp = staticCompositionLocalOf<Canapp> { error("used outside of the app") }

/** Finds out who is there before showing anything else: the server, the account, the profile, and then the pages. */
@Composable
fun App(canapp: Canapp) {
    val context = LocalContext.current
    val language = LocalConfiguration.current.locales[0].language
    CompositionLocalProvider(
        LocalCanapp provides canapp,
        LocalImages provides canapp.images,
        LocalShape provides if (canapp.tv) Shape.Tv else Shape.Hand,
        LocalWords provides remember(language) { Words(context, language) },
    ) {
        Room {
            val connection = canapp.connection
            if (connection == null) Entry("server") { FindServer(canapp::connect) }
            else
                key(connection) {
                    CompositionLocalProvider(
                        LocalServer provides connection.server,
                        LocalCache provides connection.cache,
                        content = { Door() },
                    )
                }
        }
    }
}

/** A page before the pages, with a focus of its own. */
@Composable
private fun Entry(name: String, content: @Composable () -> Unit) =
    key(name) {
        CompositionLocalProvider(LocalPageFocus provides rememberPageFocus(takes = LocalShape.current.tv), content)
    }

@Composable
private fun Door() {
    val door = watch(Queries.door)
    val account = door.value?.account
    when {
        account != null -> key(account.id) { SignedIn(account) }
        door.failed -> Entry("failed") { NoAnswer(Queries.door.key) }
        door.value == null -> Unit
        else -> Entry("sign-in") { SignIn(new = door.value.state == DoorState.New) }
    }
}

/** The server of this device does not answer: it may have moved. */
@Composable
private fun NoAnswer(about: String) {
    val t = LocalWords.current
    val cache = LocalCache.current
    val canapp = LocalCanapp.current
    Message(t(R.string.wrong), hint = t(R.string.wrong_hint)) {
        Button(t(R.string.retry), { cache.changed(about) }, Modifier.place("retry", first = true), main = true)
        Button(t(R.string.change_server), canapp::disconnect, Modifier.place("change"))
    }
}

@Composable
private fun SignedIn(account: Account) {
    val canapp = LocalCanapp.current
    val context = LocalContext.current
    val server = LocalServer.current
    val cache = LocalCache.current
    val scope = rememberCoroutineScope()
    val guard = remember { Guard() }
    val profiles = watch(Queries.profiles)

    var id by remember { mutableStateOf(canapp.settings.profile) }
    var asked by remember { mutableStateOf(false) }
    val choose = { profile: Profile? ->
        canapp.settings.profile = profile?.id
        asked = profile == null
        id = profile?.id
    }
    val all = profiles.value
    // Someone alone is not asked who they are.
    val chosen = all?.find { it.id == id } ?: all?.singleOrNull()?.takeIf { !asked }
    val profile = chosen?.takeIf { !it.locked }

    val spoken = LocalWords.current
    val words = remember(profile?.language) { profile?.let { Words(context, it.language) } ?: spoken }
    CompositionLocalProvider(LocalGuard provides guard, LocalWords provides words) {
        when {
            profiles.failed -> Entry("failed") { NoAnswer(Queries.profiles.key) }
            all == null -> Unit
            all.isEmpty() -> Entry("first") { FirstProfile(account, choose) }
            profile == null -> Entry("who") { WhoIsWatching(account, all, choose) }
            else -> {
                val leave: () -> Unit = {
                    scope.launch {
                        // Before anyone can choose again, or a PIN would not be asked.
                        if (profile.pin)
                            try {
                                server.closeProfile()
                            } catch (_: IOException) {
                                // Then the server still asks for it, later.
                            }
                        cache.changed(Queries.profiles.key)
                        choose(null)
                    }
                }
                val session =
                    remember(account, profile, words) {
                        val failed = { Toast.makeText(context, words(R.string.wrong), Toast.LENGTH_SHORT).show() }
                        Session(account, profile, server, cache, guard, canapp.connection!!.scope, failed, leave)
                    }
                LitBy(Tint.of(profile.colour))
                CompositionLocalProvider(LocalSession provides session) { key(profile.id) { Shell() } }
            }
        }
        guard.asking?.let { AskPassword(account, it::complete) }
    }
}
