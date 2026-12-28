package app.canapp.pages

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import app.canapp.BuildConfig
import app.canapp.R
import app.canapp.api.AccountKind
import app.canapp.api.Refused
import app.canapp.app.LocalCanapp
import app.canapp.app.LocalGuard
import app.canapp.app.LocalSession
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.ui.Avatar
import app.canapp.ui.Button
import app.canapp.ui.Line
import app.canapp.ui.LitBy
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Menu
import app.canapp.ui.Sheet
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.place
import app.canapp.ui.section
import java.io.IOException
import kotlinx.coroutines.launch

private enum class Changing {
    Language,
    Country,
    Sound,
    SignOut,
}

/** What this person prefers, and who this device belongs to. The rest is managed in the web app. */
@Composable
fun Settings() {
    val t = LocalWords.current
    val shape = LocalShape.current
    val session = LocalSession.current
    val server = LocalServer.current
    val (account, profile) = session.account to session.profile
    val countries = countryChoices()
    var changing by remember { mutableStateOf<Changing?>(null) }
    LitBy(Tint.of(profile.colour))

    @Composable
    fun Group(content: @Composable () -> Unit) =
        Column(
            Modifier.section().padding(horizontal = shape.edge).widthIn(max = 560.dp),
            Arrangement.spacedBy(4.dp),
        ) {
            content()
        }

    @Composable
    fun Setting(name: Int, value: String?, what: Changing, icon: Int, first: Boolean = false) =
        Line(
            t(name),
            { changing = what },
            Modifier.place("$what", first),
            value = value,
            icon = icon,
            rest = Tint.fill,
        )

    Sections(top = shape.top + 12.dp) {
        item("me") {
            Group {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Avatar(profile.name, profile.colour, 60.dp)
                    Spacer(Modifier.width(18.dp))
                    Column(Modifier.weight(1f)) {
                        Text(profile.name, style = Type.page, lines = 1)
                        if (account.name != profile.name)
                            Text(t(R.string.account_of, account.name), style = Type.small, color = Tint.quiet)
                    }
                    if (account.kind == AccountKind.Shared)
                        Button(
                            t(R.string.switch_profile),
                            session.leave,
                            Modifier.place("switch", first = true),
                            main = true,
                        )
                }
            }
        }
        item("preferences") {
            Group {
                val sole = account.kind != AccountKind.Shared
                val language = languageChoices().find { it.id == profile.language }?.text
                Setting(R.string.language_label, language, Changing.Language, R.drawable.ic_languages, sole)
                Setting(R.string.country, t.market(profile.market), Changing.Country, R.drawable.ic_globe)
                val sound = t(if (profile.original) R.string.original else R.string.dubbed)
                Setting(R.string.sound, sound, Changing.Sound, R.drawable.ic_captions)
            }
        }
        item("account") {
            Group {
                Setting(R.string.sign_out, server.address.host, Changing.SignOut, R.drawable.ic_key_round)
                Spacer(Modifier.height(20.dp))
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                    // Their terms ask for this logo and these words.
                    Image(painterResource(R.drawable.tmdb), "TMDB", Modifier.size(92.dp, 12.dp))
                    Text(
                        "This product uses the TMDB API but is not endorsed or certified by TMDB. " +
                            "Streaming platforms by JustWatch.",
                        style = Type.small,
                        color = Tint.quiet,
                    )
                }
                Spacer(Modifier.height(8.dp))
                Text("Canapp ${BuildConfig.VERSION_NAME}", style = Type.small, color = Tint.quiet)
            }
        }
    }

    val close = { changing = null }
    when (changing) {
        null -> Unit
        Changing.Language ->
            Menu(
                t(R.string.language_label),
                languageChoices(),
                profile.language,
                { language -> session.change { it.copy(language = language) } },
                close,
            )
        Changing.Country ->
            Menu(
                t(R.string.country),
                countries,
                profile.market,
                { market -> session.change { it.copy(market = market) } },
                close,
            )
        Changing.Sound ->
            Menu(
                t(R.string.sound),
                soundChoices(t),
                profile.original,
                { original -> session.change { it.copy(original = original) } },
                close,
            )
        Changing.SignOut -> SignOut(close)
    }
}

@Composable
private fun SignOut(close: () -> Unit) {
    val t = LocalWords.current
    val scope = rememberCoroutineScope()
    val server = LocalServer.current
    val cache = LocalCache.current
    val guard = LocalGuard.current
    val settings = LocalCanapp.current.settings
    var failed by remember { mutableStateOf(false) }
    val signOut: () -> Unit = {
        scope.launch {
            failed = false
            try {
                val here = server.devices().find { it.here }
                if (here != null) guard.run { server.dismiss(here.id) } ?: return@launch close()
            } catch (e: IOException) {
                // Someone else may have signed it out meanwhile.
                if ((e as? Refused)?.status != 401) {
                    failed = true
                    return@launch
                }
            }
            settings.profile = null
            cache.doorChanged()
        }
    }
    Sheet(t(R.string.sign_out), close) { leave ->
        Column(Modifier.padding(28.dp, 0.dp, 28.dp, 28.dp), Arrangement.spacedBy(12.dp)) {
            Text(t(R.string.sign_out_sure), color = Tint.quiet)
            if (failed) Text("${t(R.string.wrong)}. ${t(R.string.wrong_hint)}", color = Tint.alert)
            Spacer(Modifier.height(4.dp))
            val wide = Modifier.fillMaxWidth()
            Button(t(R.string.sign_out), signOut, wide.place("yes"), main = true)
            Button(t(R.string.cancel), leave, wide.place("no", first = true))
        }
    }
}
