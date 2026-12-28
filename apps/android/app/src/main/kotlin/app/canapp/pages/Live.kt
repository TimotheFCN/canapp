package app.canapp.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Channel
import app.canapp.api.Programme
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.app.Scrolls
import app.canapp.data.Clock
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.When
import app.canapp.data.Words
import app.canapp.data.at
import app.canapp.data.kept
import app.canapp.data.watch
import app.canapp.ui.Button
import app.canapp.ui.ChannelLogo
import app.canapp.ui.Choice
import app.canapp.ui.Choices
import app.canapp.ui.Failed
import app.canapp.ui.Icon
import app.canapp.ui.Line
import app.canapp.ui.LitBy
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Menu
import app.canapp.ui.Message
import app.canapp.ui.OnAir
import app.canapp.ui.Pick
import app.canapp.ui.Pressable
import app.canapp.ui.Sheet
import app.canapp.ui.Surface
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.place
import kotlinx.coroutines.delay

private const val FAVOURITES = "favourites"
private const val EVENTS = "events"

/** In the order of a TV guide. */
private val TOPICS =
    listOf(
        "general",
        "news",
        "sport",
        "movies",
        "kids",
        "animation",
        "documentary",
        "entertainment",
        "music",
        "nonstop",
        "other",
    )

/** The channels of a country, by what they are about. */
@Composable
fun Live() {
    val t = LocalWords.current
    val shape = LocalShape.current
    val cache = LocalCache.current
    val session = LocalSession.current
    val navigator = LocalNavigator.current
    val profile = session.profile
    var market by rememberSaveable { mutableStateOf(profile.market) }
    var tonight by rememberSaveable { mutableStateOf(false) }
    var wanted by rememberSaveable { mutableStateOf<String?>(null) }
    var choosing by remember { mutableStateOf(false) }
    var asked by remember { mutableStateOf<Channel?>(null) }

    val countries = watch(Queries.markets).value.orEmpty().filter { it.titles > 0 || it.id == market }
    val normal = watch(Queries.channels(profile.id, market))
    val special = watch(Queries.channels(profile.id, market, event = true)).value.orEmpty()
    val from = remember { Words.eveningOf(Clock.present().toLong()) }
    val evening = if (tonight) watch(Queries.evening(profile.id, market, from)) else null
    val ofEvening = evening?.value

    val all = normal.value.orEmpty()
    val byTopic =
        remember(normal.value, special, tonight, ofEvening) {
            val shown = if (tonight) all.filter { ofEvening?.get(it.title.id)?.isNotEmpty() == true } else all
            val groups = shown.groupBy { it.topic?.takeIf(TOPICS::contains) ?: "other" }
            buildMap {
                shown.filter { it.favourite }.takeIf { it.isNotEmpty() }?.let { put(FAVOURITES, it) }
                for (topic in TOPICS) groups[topic]?.let { put(topic, it) }
                if (!tonight && special.isNotEmpty()) put(EVENTS, special)
            }
        }
    val topic = wanted?.takeIf { it in byTopic } ?: byTopic.keys.firstOrNull()
    // It stays, also when a first favourite comes before it.
    LaunchedEffect(topic) { if (wanted == null) wanted = topic }
    val shown = byTopic[topic].orEmpty()
    fun named(id: String) =
        when (id) {
            FAVOURITES -> t(R.string.favourites)
            EVENTS -> t(R.string.events)
            else -> t.genre(id)
        }

    Scrolls("live", { false }) {}
    Column(
        (if (shape.tv) Modifier else Modifier.statusBarsPadding()).fillMaxSize().padding(top = shape.top),
    ) {
        if (!shape.tv) Text(t(R.string.live), Modifier.padding(horizontal = shape.edge), Type.page)
        Row(
            Modifier.fillMaxWidth().padding(vertical = if (shape.tv) 0.dp else 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Choices(
                listOf(Choice(false, t(R.string.now)), Choice(true, t(R.string.tonight))),
                tonight,
                { tonight = it },
                Modifier.weight(1f),
                "when",
            )
            if (countries.size > 1)
                Pick(
                    t(R.string.country),
                    t.market(market),
                    { choosing = true },
                    Modifier.padding(end = shape.edge).place("country"),
                )
        }
        when {
            normal.failed || evening?.failed == true -> Failed({ cache.changed("channels", "evening") })
            normal.value == null || (tonight && ofEvening == null) -> Unit
            topic == null ->
                Message(t(if (tonight) R.string.nothing_tonight else R.string.no_channels), icon = R.drawable.ic_tv)
            shape.tv ->
                Panes(byTopic.keys.toList(), topic, ::named, { wanted = it }) {
                    Channels(shown, "$topic $tonight $market", ofEvening.takeIf { tonight })
                }
            else -> {
                Choices(byTopic.keys.map { Choice(it, named(it)) }, topic, { wanted = it })
                key(topic, tonight, market) {
                    LazyColumn(contentPadding = PaddingValues(shape.edge, 12.dp, shape.edge, shape.bottom)) {
                        items(shown, key = { it.title.id }) { channel ->
                            val open = {
                                navigator.open(
                                    if (tonight) Route.Channel(channel.title) else Route.Watch(channel.title),
                                )
                            }
                            Pressable(
                                open,
                                Modifier.fillMaxWidth(),
                                rest = androidx.compose.ui.graphics.Color.Transparent,
                                onLongClick = { asked = channel },
                                padding = PaddingValues(vertical = 10.dp),
                            ) {
                                ChannelLine(channel, ofEvening?.get(channel.title.id).takeIf { tonight }, it)
                            }
                        }
                    }
                }
            }
        }
    }
    if (choosing)
        Menu(
            t(R.string.country),
            countries.sortedBy { it.id == "other" }.map { Choice(it.id, t.market(it.id)) },
            market,
            { market = it },
            { choosing = false },
        )
    asked?.let { ChannelMenu(it) { asked = null } }
}

/** What channels are about on the left, and beside it the channels themselves. */
@Composable
private fun Panes(
    topics: List<String>,
    topic: String,
    named: (String) -> String,
    choose: (String) -> Unit,
    channels: @Composable () -> Unit,
) {
    val edge = LocalShape.current.edge
    var near by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(near) {
        delay(160)
        near?.let(choose)
    }
    Row(Modifier.fillMaxSize().padding(start = edge, top = 18.dp)) {
        LazyColumn(
            Modifier.width(196.dp).fillMaxHeight().focusRestorer().onFocusChanged { if (!it.hasFocus) near = null },
            contentPadding = PaddingValues(bottom = edge),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            items(topics, key = { it }) { one ->
                Pressable(
                    { choose(one) },
                    Modifier.fillMaxWidth().onFocusChanged { if (it.isFocused) near = one }.place("topic $one"),
                    chosen = one == topic,
                    rest = androidx.compose.ui.graphics.Color.Transparent,
                    padding = PaddingValues(horizontal = 16.dp),
                ) {
                    Text(named(one), style = Type.button, color = it.text, lines = 1)
                }
            }
        }
        channels()
    }
}

/** The channels, and what there is to know about the one with the focus. */
@Composable
private fun Channels(channels: List<Channel>, name: String, evening: Map<String, List<Programme>>?) {
    val navigator = LocalNavigator.current
    val edge = LocalShape.current.edge
    var asked by remember { mutableStateOf<Channel?>(null) }
    key(name) {
        var near by rememberSaveable { mutableStateOf<String?>(null) }
        Row {
            LazyColumn(
                Modifier.weight(1f).fillMaxHeight().padding(start = 18.dp).focusRestorer(),
                rememberLazyListState(),
                contentPadding = PaddingValues(bottom = edge),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                itemsIndexed(channels, key = { _, it -> it.title.id }) { i, channel ->
                    Pressable(
                        {
                            navigator.open(
                                if (evening != null) Route.Channel(channel.title) else Route.Watch(channel.title),
                            )
                        },
                        Modifier.fillMaxWidth()
                            .onFocusChanged { if (it.isFocused) near = channel.title.id }
                            .place(channel.title.id, first = i == 0),
                        rest = androidx.compose.ui.graphics.Color.Transparent,
                        onLongClick = { asked = channel },
                        padding = PaddingValues(10.dp, 8.dp),
                    ) {
                        ChannelLine(channel, evening?.get(channel.title.id), it)
                    }
                }
            }
            val shown = channels.find { it.title.id == near } ?: channels.firstOrNull()
            Box(Modifier.width(290.dp).padding(start = 28.dp, end = edge)) {
                if (shown != null) Told(shown, evening?.get(shown.title.id)?.firstOrNull() ?: shown.now)
            }
        }
    }
    asked?.let { ChannelMenu(it) { asked = null } }
}

@Composable
fun androidx.compose.foundation.layout.RowScope.ChannelLine(
    channel: Channel,
    evening: List<Programme>?,
    surface: Surface,
) {
    val t = LocalWords.current
    val (now, name) = channel.now to channel.title.name
    ChannelLogo(channel.title, LocalSession.current.profile.id, Modifier.size(86.dp, 52.dp), small = true)
    Spacer(Modifier.width(16.dp))
    Column(Modifier.weight(1f)) {
        if (evening != null) {
            Text(name, style = Type.small, color = surface.quiet, lines = 1)
            for (programme in evening.take(2)) Row {
                Text(t.time(programme.start), Modifier.width(50.dp), Type.clock, surface.quiet)
                Text(programme.title, style = Type.name, color = surface.text, lines = 1)
            }
            return@Column
        }
        Text(now?.title ?: name, style = Type.name, color = surface.text, lines = 1)
        Text(
            if (now != null) "$name, ${t(R.string.until, t.time(now.stop))}" else t(R.string.no_guide),
            style = Type.small,
            color = surface.quiet,
            lines = 1,
        )
    }
    if (channel.favourite) Icon(R.drawable.ic_star_filled, Modifier.padding(start = 10.dp), 14.dp, surface.quiet)
}

/** What is on, and what else can be done with the channel. */
@Composable
private fun Told(channel: Channel, programme: Programme?) {
    val t = LocalWords.current
    val session = LocalSession.current
    val navigator = LocalNavigator.current
    val title = channel.title
    val now = Clock.present()
    LitBy(title.image?.let { LocalServer.current.logo(title.id, session.profile.id) })
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (programme != null) {
            Text(programme.title, style = Type.heading, lines = 3)
            Text("${t.time(programme.start)} – ${t.time(programme.stop)}", style = Type.small, color = Tint.quiet)
            if (programme.at(now) == When.On) OnAir(programme)
            programme.subtitle?.let { Text(it, style = Type.name, lines = 2) }
            programme.description?.let { Text(it, style = Type.small, color = Tint.quiet, lines = 6) }
        } else Text(title.name, style = Type.heading, lines = 3)
        val next = channel.next.takeIf { programme == channel.now }
        if (next != null)
            Text("${t.time(next.start)}  ${next.title}", style = Type.small, color = Tint.quiet, lines = 1)
        Spacer(Modifier.height(4.dp))
        if (programme?.at(now) == When.On && programme.kept(channel.replayDays, now))
            Button(
                t(R.string.from_start),
                { navigator.open(Route.Watch(title, at = programme.start + 1)) },
                Modifier.fillMaxWidth().place("start"),
                R.drawable.ic_rotate_ccw,
            )
        if (title.guide != null)
            Button(
                t(R.string.guide),
                { navigator.open(Route.Channel(title)) },
                Modifier.fillMaxWidth().place("guide"),
                R.drawable.ic_calendar_days,
            )
        Button(
            t(R.string.favourites),
            { session.favourite(title.id, !channel.favourite) },
            Modifier.fillMaxWidth().place("favourite"),
            if (channel.favourite) R.drawable.ic_star_filled else R.drawable.ic_star,
        )
    }
}

@Composable
private fun ChannelMenu(channel: Channel, close: () -> Unit) {
    val t = LocalWords.current
    val session = LocalSession.current
    val navigator = LocalNavigator.current
    val title = channel.title
    val now = channel.now
    fun open(route: Route) {
        close()
        navigator.open(route)
    }
    Sheet(title.name, close) { leave ->
        Column(Modifier.padding(12.dp, 4.dp, 12.dp, 24.dp)) {
            Line(t(R.string.watch_live), { open(Route.Watch(title)) }, Modifier.place("watch", true))
            if (now?.kept(channel.replayDays, Clock.present()) == true)
                Line(t(R.string.from_start), { open(Route.Watch(title, at = now.start + 1)) }, Modifier.place("start"))
            if (title.guide != null) Line(t(R.string.guide), { open(Route.Channel(title)) }, Modifier.place("guide"))
            Line(
                t(if (channel.favourite) R.string.remove_favourite else R.string.add_favourite),
                {
                    session.favourite(title.id, !channel.favourite)
                    leave()
                },
                Modifier.place("favourite"),
            )
        }
    }
}
