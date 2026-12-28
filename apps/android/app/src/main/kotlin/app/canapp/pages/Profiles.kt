package app.canapp.pages

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Account
import app.canapp.api.AccountKind
import app.canapp.api.NewProfile
import app.canapp.api.Password
import app.canapp.api.Pin
import app.canapp.api.Profile
import app.canapp.app.LocalGuard
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.Words
import app.canapp.data.watch
import app.canapp.ui.Avatar
import app.canapp.ui.Button
import app.canapp.ui.Choice
import app.canapp.ui.Field
import app.canapp.ui.Icon
import app.canapp.ui.Line
import app.canapp.ui.LitBy
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Menu
import app.canapp.ui.Sheet
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.Typed
import app.canapp.ui.place
import java.io.IOException
import java.text.Collator
import java.util.Locale
import kotlin.random.Random
import kotlinx.coroutines.launch

/** "Who is watching?", among the profiles of the account. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun WhoIsWatching(account: Account, profiles: List<Profile>, choose: (Profile) -> Unit) {
    val t = LocalWords.current
    var adding by remember { mutableStateOf(false) }
    var entering by remember { mutableStateOf<Profile?>(null) }
    var near by remember { mutableStateOf(profiles.first()) }
    // The room takes the colour of who comes near.
    LitBy(Tint.of(near.colour))
    Column(
        Modifier.fillMaxSize().systemBarsPadding().verticalScroll(rememberScrollState()).padding(24.dp),
        Arrangement.Center,
        Alignment.CenterHorizontally,
    ) {
        Text(t(R.string.who), style = Type.title, align = TextAlign.Center)
        Spacer(Modifier.height(44.dp))
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(28.dp, Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(28.dp),
        ) {
            profiles.forEachIndexed { i, one ->
                Person(
                    one.name,
                    { if (one.locked) entering = one else choose(one) },
                    Modifier.onFocusChanged { if (it.isFocused) near = one }.place("${one.id}", first = i == 0),
                    one.locked,
                ) {
                    Avatar(one.name, one.colour, 112.dp)
                }
            }
            Person(t(R.string.new_profile), { adding = true }, Modifier.place("new")) {
                Box(Modifier.size(112.dp).clip(CircleShape).background(Tint.fillMore), Alignment.Center) {
                    Icon(R.drawable.ic_plus, size = 34.dp)
                }
            }
        }
    }
    entering?.let { EnterPin(it, { choose(it) }) { entering = null } }
    if (adding)
        Sheet(t(R.string.new_profile), { adding = false }) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(28.dp, 0.dp, 28.dp, 28.dp)) {
                ProfileForm(account, profiles.first(), t(R.string.save), choose)
            }
        }
}

@Composable
private fun Person(
    name: String,
    choose: () -> Unit,
    modifier: Modifier,
    locked: Boolean = false,
    picture: @Composable () -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    Column(
        modifier.width(136.dp).clickable(source, null, onClick = choose),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.border(3.dp, if (focused) Tint.lamp else Color.Transparent, CircleShape).padding(6.dp)) {
            picture()
        }
        Spacer(Modifier.height(12.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(name, style = Type.heading, color = if (focused) Tint.text else Tint.quiet, lines = 1)
            if (locked) Icon(R.drawable.ic_lock, Modifier.padding(start = 7.dp), 15.dp, Tint.quiet)
        }
    }
}

/** The first profile of an account, made as it opens. */
@Composable
fun FirstProfile(account: Account, done: (Profile) -> Unit) {
    val t = LocalWords.current
    val shared = account.kind == AccountKind.Shared
    EntryLayout(
        t(R.string.hello, account.name),
        t(if (shared) R.string.first_of_profiles else R.string.first_profile),
    ) {
        ProfileForm(account, null, t(R.string.continue_setup), done)
    }
}

fun languageChoices() =
    Words.LANGUAGES.map { id ->
        val own = Locale.forLanguageTag(id)
        Choice(id, own.getDisplayLanguage(own).replaceFirstChar { it.titlecase(own) })
    }

fun soundChoices(t: Words) = listOf(Choice(false, t(R.string.dubbed)), Choice(true, t(R.string.original)))

@Composable
fun countryChoices(): List<Choice<String>> {
    val t = LocalWords.current
    val markets = watch(Queries.markets).value.orEmpty()
    return remember(markets, t) {
        val order = Collator.getInstance(Locale.forLanguageTag(t.language))
        markets
            .filter { it.id != "other" }
            .map { Choice(it.id, t.market(it.id)) }
            .sortedWith { a, b ->
                order.compare(a.text, b.text)
            }
    }
}

/** The country of the device, if it is one we know. */
private fun deviceMarket(known: List<Choice<String>>): String {
    val country = Locale.getDefault().country.lowercase(Locale.ROOT).let { if (it == "gb") "uk" else it }
    return known.find { it.id == country }?.id ?: "fr"
}

private enum class Question {
    Language,
    Country,
    Sound,
}

/** A new person, with all there is to choose. [like]: has the same language and country, most of the time. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.ProfileForm(account: Account, like: Profile?, button: String, done: (Profile) -> Unit) {
    val t = LocalWords.current
    val server = LocalServer.current
    val cache = LocalCache.current
    val guard = LocalGuard.current
    val tv = LocalShape.current.tv
    val scope = rememberCoroutineScope()
    val countries = countryChoices()
    var name by rememberSaveable { mutableStateOf(if (account.kind == AccountKind.Shared) "" else account.name) }
    var colour by rememberSaveable { mutableIntStateOf(Random.nextInt(Tint.people.size)) }
    var language by rememberSaveable { mutableStateOf(like?.language ?: t.language) }
    var chosen by rememberSaveable { mutableStateOf(like?.market) }
    var original by rememberSaveable { mutableStateOf(false) }
    var child by rememberSaveable { mutableStateOf(false) }
    var asking by remember { mutableStateOf<Question?>(null) }
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val market = chosen ?: deviceMarket(countries)
    val save: () -> Unit = {
        if (name.isNotBlank() && !saving)
            scope.launch {
                saving = true
                problem = null
                val new = NewProfile(child, colour, language, market, name.trim(), original)
                try {
                    guard
                        .run { server.addProfile(new) }
                        ?.let {
                            cache.changed(Queries.profiles.key)
                            done(it)
                        }
                } catch (e: IOException) {
                    problem = refusal(e, t(R.string.wrong_password_only), t)
                }
                saving = false
            }
    }
    Field(name, { name = it.take(30) }, Typed.Name, Modifier.place("name", first = true), t(R.string.name))
    Spacer(Modifier.height(16.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Tint.people.forEachIndexed { i, tint ->
            Colour(tint, i == colour, { colour = i }, Modifier.place("colour $i"))
        }
    }
    Spacer(Modifier.height(16.dp))
    val rest = if (tv) Tint.fill else Tint.fillMore
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        fun named(of: List<Choice<*>>, id: Any) = of.find { it.id == id }?.text
        Line(
            t(R.string.language_label),
            { asking = Question.Language },
            Modifier.place("language"),
            value = named(languageChoices(), language),
            rest = rest,
        )
        Line(
            t(R.string.country),
            { asking = Question.Country },
            Modifier.place("country"),
            value = named(countries, market),
            rest = rest,
        )
        Line(
            t(R.string.sound),
            { asking = Question.Sound },
            Modifier.place("sound"),
            value = named(soundChoices(t), original),
            rest = rest,
        )
        if (account.kind != AccountKind.Admin)
            Line(
                t(R.string.child_profile),
                { child = !child },
                Modifier.place("child"),
                value = t(if (child) R.string.on else R.string.off_state),
                rest = rest,
            )
    }
    Problem(problem)
    Spacer(Modifier.height(20.dp))
    Button(button, save, Modifier.place("save"), main = true, enabled = !saving && name.isNotBlank())

    val close = { asking = null }
    when (asking) {
        null -> Unit
        Question.Language -> Menu(t(R.string.language_label), languageChoices(), language, { language = it }, close)
        Question.Country -> Menu(t(R.string.country), countries, market, { chosen = it }, close)
        Question.Sound -> Menu(t(R.string.sound), soundChoices(t), original, { original = it }, close)
    }
}

@Composable
private fun Colour(tint: Color, chosen: Boolean, choose: () -> Unit, modifier: Modifier) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    Box(
        modifier
            .border(3.dp, if (focused) Tint.lamp else Color.Transparent, CircleShape)
            .padding(6.dp)
            .size(34.dp)
            .clip(CircleShape)
            .background(tint)
            .clickable(source, null, onClick = choose),
        Alignment.Center,
    ) {
        if (chosen) Icon(R.drawable.ic_check, color = Tint.ink)
    }
}

/** Before entering someone's profile. */
@Composable
private fun EnterPin(profile: Profile, enter: () -> Unit, close: () -> Unit) {
    val t = LocalWords.current
    val server = LocalServer.current
    val cache = LocalCache.current
    val scope = rememberCoroutineScope()
    var pin by remember { mutableStateOf("") }
    var asking by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val typed = { digit: Char ->
        if (!asking && pin.length < 4) pin += digit
        if (!asking && pin.length == 4) {
            asking = true
            scope.launch {
                try {
                    server.openProfile(profile.id, Pin(pin))
                    // What was refused meanwhile is asked again.
                    cache.put(Queries.profiles, server.profiles())
                    cache.changed()
                    enter()
                } catch (e: IOException) {
                    problem = refusal(e, t(R.string.wrong_pin), t)
                }
                pin = ""
                asking = false
            }
        }
    }
    Sheet(t(R.string.pin_of, profile.name), close) {
        Column(
            Modifier.fillMaxWidth().padding(28.dp, 8.dp, 28.dp, 32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                repeat(4) {
                    Box(
                        Modifier.size(16.dp)
                            .clip(CircleShape)
                            .background(if (it < pin.length) Tint.text else Tint.fillMost),
                    )
                }
            }
            Problem(problem)
            Spacer(Modifier.height(26.dp))
            // Digits to go to: a remote rarely has them, and the keyboard would hide what is asked.
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (row in listOf("123", "456", "789", " 0<")) Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    for (key in row) Key(key, { if (key == '<') pin = pin.dropLast(1) else typed(key) })
                }
            }
        }
    }
}

@Composable
private fun Key(key: Char, press: () -> Unit) {
    val size = Modifier.size(76.dp, 52.dp)
    if (key == ' ') return Spacer(size)
    app.canapp.ui.Pressable(
        press,
        size.place("key $key", first = key == '1'),
        rest = Tint.fillMore,
        padding = androidx.compose.foundation.layout.PaddingValues(0.dp),
    ) {
        Box(Modifier.fillMaxWidth(), Alignment.Center) {
            if (key == '<') Icon(R.drawable.ic_arrow_left, color = it.text)
            else Text("$key", style = Type.heading, color = it.text)
        }
    }
}

/** For a change that only who knows the password may make. */
@Composable
fun AskPassword(account: Account, given: (Boolean) -> Unit) {
    val t = LocalWords.current
    val server = LocalServer.current
    val scope = rememberCoroutineScope()
    var password by remember { mutableStateOf("") }
    var asking by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val send: () -> Unit = {
        if (password.isNotEmpty() && !asking)
            scope.launch {
                asking = true
                problem = null
                try {
                    server.trust(Password(password))
                    given(true)
                } catch (e: IOException) {
                    problem = refusal(e, t(R.string.wrong_password_only), t)
                }
                asking = false
            }
    }
    Sheet(t(R.string.confirm_password), { given(false) }) {
        Column(Modifier.padding(28.dp, 0.dp, 28.dp, 28.dp)) {
            Text(t(R.string.account_of, account.name), color = Tint.quiet)
            Spacer(Modifier.height(16.dp))
            Field(password, { password = it }, Typed.Password, Modifier.place("password", first = true), done = send)
            Problem(problem)
            Spacer(Modifier.height(20.dp))
            Button(t(R.string.continue_setup), send, Modifier.place("send"), main = true, enabled = !asking)
        }
    }
}
