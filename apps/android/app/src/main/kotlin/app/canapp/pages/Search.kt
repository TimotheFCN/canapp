package app.canapp.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Kind
import app.canapp.api.Showing
import app.canapp.api.Sort
import app.canapp.app.LocalCanapp
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.data.Clock
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.When
import app.canapp.data.Words
import app.canapp.data.at
import app.canapp.data.watch
import app.canapp.ui.Card
import app.canapp.ui.ChannelLogo
import app.canapp.ui.Choice
import app.canapp.ui.Choices
import app.canapp.ui.Failed
import app.canapp.ui.Field
import app.canapp.ui.LocalShape
import app.canapp.ui.Message
import app.canapp.ui.OnAir
import app.canapp.ui.Shelf
import app.canapp.ui.ShelfWaiting
import app.canapp.ui.Text
import app.canapp.ui.Type
import app.canapp.ui.Typed
import app.canapp.ui.place
import app.canapp.ui.section
import kotlinx.coroutines.delay

/** Titles, channels, people and programmes, by a few letters. */
@Composable
fun Search(asked: String) {
    val t = LocalWords.current
    val shape = LocalShape.current
    var text by rememberSaveable { mutableStateOf(asked) }
    var q by rememberSaveable { mutableStateOf(asked) }
    LaunchedEffect(text) {
        // Between two letters, nobody waits for an answer.
        if (text.trim() != q) delay(300)
        q = text.trim()
    }
    Sections {
        item("field") {
            Column(Modifier.section().padding(horizontal = shape.edge).widthIn(max = 560.dp)) {
                Field(
                    text,
                    { text = it },
                    Typed.Search,
                    Modifier.place("field", first = true),
                    hint = t(R.string.search_hint),
                    icon = R.drawable.ic_search,
                )
            }
        }
        if (q.length < 2) item("before") { Before { text = it } } else item("found") { Found(q) }
    }
}

/** While nothing is typed: what was looked for, and what everyone watches. */
@Composable
private fun Before(search: (String) -> Unit) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val settings = LocalCanapp.current.settings
    val profile = LocalSession.current.profile.id
    val searches = remember { settings.searches }
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        if (searches.isNotEmpty())
            Column(Modifier.section()) {
                Text(t(R.string.recent_searches), Modifier.padding(horizontal = shape.edge), Type.heading)
                Spacer(Modifier.height(14.dp))
                Choices(searches.map { Choice<String?>(it, it) }, null, { search(it!!) }, name = "searched")
            }
        for ((name, kind) in listOf(R.string.popular_films to Kind.Movie, R.string.popular_series to Kind.Series)) {
            val titles = watch(Queries.offered(profile, kind, null, Sort.Popular))
            if (titles.value == null && !titles.failed) ShelfWaiting()
            else if (!titles.value.isNullOrEmpty()) Posters(t(name), titles.value)
        }
    }
}

@Composable
private fun Found(q: String) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val cache = LocalCache.current
    val navigator = LocalNavigator.current
    val profile = LocalSession.current.profile
    val settings = LocalCanapp.current.settings
    var open by remember { mutableStateOf<Showing?>(null) }
    val (live, films, series) =
        listOf(Kind.Live, Kind.Movie, Kind.Series).map { watch(Queries.search(profile.id, q, it, profile.market)) }
    val programmes = watch(Queries.programmes(profile.id, q))
    // What led somewhere is worth finding again.
    val remember = { settings.searches = (listOf(q) + settings.searches.filter { it != q }).take(6) }

    val all = listOf(live, films, series, programmes)
    val found = all.any { !it.value.isNullOrEmpty() }
    when {
        found -> Unit
        all.any { it.failed } -> return Failed({ cache.changed("search", "programmes") }, Modifier.height(300.dp))
        all.any { it.value == null } -> return ShelfWaiting()
        else ->
            return Message(t(R.string.nothing, q), Modifier.height(300.dp).fillMaxSize(), icon = R.drawable.ic_search)
    }
    Column(verticalArrangement = Arrangement.spacedBy(32.dp)) {
        if (!live.value.isNullOrEmpty())
            Shelf(t(R.string.channels), live.value, { it.id }, 168.dp) { it, modifier ->
                val watch = {
                    remember()
                    navigator.open(it)
                }
                Card(
                    watch,
                    modifier,
                    16 / 9f,
                    it.name,
                    it.market?.takeIf { m -> m != profile.market }?.let(t::market),
                ) {
                    ChannelLogo(it, profile.id, Modifier.fillMaxSize())
                }
            }
        if (!films.value.isNullOrEmpty()) Posters(t(R.string.films), films.value) { remember() }
        if (!series.value.isNullOrEmpty()) Posters(t(R.string.series), series.value) { remember() }
        if (!programmes.value.isNullOrEmpty())
            Shelf(
                t(R.string.on_tv),
                programmes.value,
                { "${it.channel.id} ${it.programme.start}" },
                shape.still,
            ) { it, modifier ->
                val on = it.programme.at(Clock.present()) == When.On
                val start = it.programme.start
                Card(
                    { open = it },
                    modifier,
                    16 / 9f,
                    it.programme.title,
                    if (on) t(R.string.now) else "${t.day(Words.dayOf(start))}, ${t.time(start)}",
                ) {
                    ChannelLogo(it.channel, profile.id, Modifier.fillMaxSize())
                    if (on) OnAir(it.programme, Modifier.align(Alignment.BottomCenter).padding(8.dp))
                }
            }
    }
    open?.let { ProgrammeSheet(it.channel, it.programme, it.replayDays) { open = null } }
}
