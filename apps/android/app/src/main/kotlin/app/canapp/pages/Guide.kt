package app.canapp.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Programme
import app.canapp.api.Title
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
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
import app.canapp.ui.LitBy
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Message
import app.canapp.ui.OnAir
import app.canapp.ui.Pressable
import app.canapp.ui.Sheet
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.place
import kotlinx.coroutines.delay

/** One channel, and its programmes. */
@Composable
fun ChannelPage(channel: Title) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val session = LocalSession.current
    val navigator = LocalNavigator.current
    val profile = session.profile.id
    val favourite = watch(Queries.title(profile, channel.id)).value?.favourite == true
    var asked by remember { mutableStateOf<Programme?>(null) }
    val replayDays = watch(Queries.schedule(profile, channel.id)).value?.replayDays ?: 0
    LitBy(channel.image?.let { LocalServer.current.logo(channel.id, profile) })
    Column((if (shape.tv) Modifier else Modifier.statusBarsPadding()).fillMaxSize().padding(top = 28.dp)) {
        Row(Modifier.padding(horizontal = shape.edge), verticalAlignment = Alignment.CenterVertically) {
            ChannelLogo(channel, profile, Modifier.size(100.dp, 60.dp), small = true)
            Spacer(Modifier.width(18.dp))
            Text(channel.name, Modifier.weight(1f), Type.page, lines = 1)
            Spacer(Modifier.width(12.dp))
            Button(
                t(R.string.watch_live),
                { navigator.open(Route.Watch(channel)) },
                Modifier.place("watch", first = true),
                R.drawable.ic_play,
                main = true,
            )
            if (!shape.tv) return@Row
            Spacer(Modifier.width(10.dp))
            Button(
                t(R.string.favourites),
                { session.favourite(channel.id, !favourite) },
                Modifier.place("favourite"),
                if (favourite) R.drawable.ic_star_filled else R.drawable.ic_star,
            )
        }
        Spacer(Modifier.height(20.dp))
        Programmes(channel.id, null) { programme ->
            if (programme.at(Clock.present()) == When.Over && programme.kept(replayDays, Clock.present()))
                navigator.open(Route.Watch(channel, at = programme.start + 1))
            else asked = programme
        }
    }
    asked?.let { ProgrammeSheet(channel, it, replayDays) { asked = null } }
}

/** What can be there instead of the programmes. */
class Instead(val name: String, val shown: Boolean, val show: (Boolean) -> Unit, val list: @Composable () -> Unit)

/**
 * What a channel showed and will show, by day. It opens at [at], or on what is on now. [again]: from the start of what
 * is on, by a button of its own.
 */
@Composable
fun Programmes(
    channel: String,
    at: Double?,
    instead: Instead? = null,
    again: ((Programme) -> Unit)? = null,
    open: (Programme) -> Unit,
) {
    val t = LocalWords.current
    val cache = LocalCache.current
    val edge = LocalShape.current.edge
    val asked = watch(Queries.schedule(LocalSession.current.profile.id, channel))
    val schedule = asked.value
    if (asked.failed) return Failed({ cache.changed("schedule") })
    if (schedule == null) return
    if (schedule.programmes.isEmpty()) return Message(t(R.string.no_guide), icon = R.drawable.ic_tv)
    val now by
        produceState(Clock.present()) {
            while (true) {
                delay(30_000)
                value = Clock.present()
            }
        }
    val days = remember(schedule) { schedule.programmes.groupBy { Words.dayOf(it.start) }.toSortedMap() }
    val opened = remember(at) { at ?: now }
    // After midnight, it can still be a programme of the evening before. When two overlap, the player
    // names the last one.
    val current = remember(schedule, opened) { schedule.programmes.findLast { opened >= it.start && opened < it.stop } }
    val here = Words.dayOf(current?.start ?: opened.toLong())
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    val day = days.keys.find { "$it" == chosen } ?: here.takeIf { it in days } ?: days.firstKey()
    val shown = days.getValue(day)
    Column {
        val which = days.keys.map { Choice("$it", t.day(it)) }
        if (instead == null) Choices(which, "$day", { chosen = it }, name = "day")
        else
            Row(Modifier.padding(start = edge), verticalAlignment = Alignment.CenterVertically) {
                Button(instead.name, { instead.show(!instead.shown) }, chosen = instead.shown)
                Choices(
                    which,
                    "$day".takeIf { !instead.shown },
                    {
                        chosen = it
                        instead.show(false)
                    },
                    name = "day",
                    edge = PaddingValues(start = 8.dp, end = edge),
                    shown = days.keys.indexOf(day),
                )
            }
        Spacer(Modifier.height(12.dp))
        if (instead?.shown == true) return@Column instead.list()
        key(day) {
            val begin = shown.indexOf(current).coerceAtLeast(0)
            LazyColumn(
                Modifier.focusRestorer(),
                rememberLazyListState((begin - 1).coerceAtLeast(0)),
                contentPadding = PaddingValues(edge - 16.dp, 0.dp, edge - 16.dp, LocalShape.current.bottom),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                itemsIndexed(shown, key = { _, it -> it.start }) { i, programme ->
                    val state = programme.at(now)
                    val kept = programme.kept(schedule.replayDays, now)
                    Pressable(
                        { open(programme) },
                        Modifier.fillMaxWidth().place("programme ${programme.start}", first = at != null && i == begin),
                        rest = if (programme == current) Tint.fill else Color.Transparent,
                        padding = PaddingValues(16.dp, 10.dp),
                    ) { surface ->
                        val able = if (state == When.On || kept) surface.text else surface.quiet
                        Text(t.time(programme.start), Modifier.width(62.dp).align(Alignment.Top), Type.clock, able)
                        Column(Modifier.weight(1f)) {
                            Text(programme.title, style = Type.name, color = able, lines = 1)
                            val more = programme.subtitle ?: programme.description
                            if (more != null)
                                Text(
                                    more,
                                    style = Type.small,
                                    color = surface.quiet,
                                    lines = if (again != null && programme == current) 3 else 1,
                                )
                            if (state == When.On && again != null && kept)
                                Button(
                                    t(R.string.from_start),
                                    { again(programme) },
                                    Modifier.padding(top = 10.dp, bottom = 4.dp),
                                )
                            else if (state == When.On) OnAir(programme, Modifier.padding(top = 8.dp))
                        }
                        if (state == When.Over && kept)
                            Icon(R.drawable.ic_play, Modifier.padding(start = 12.dp), 16.dp, surface.quiet)
                    }
                }
            }
        }
    }
}

/** One programme, and what can be done with it now. */
@Composable
fun ProgrammeSheet(channel: Title, programme: Programme, replayDays: Long, close: () -> Unit) {
    val t = LocalWords.current
    val navigator = LocalNavigator.current
    val now = Clock.present()
    val state = programme.at(now)
    val kept = programme.kept(replayDays, now)
    fun watch(at: Long?) {
        close()
        navigator.open(Route.Watch(channel, at = at))
    }
    Sheet(programme.title, close) { leave ->
        Column(Modifier.padding(28.dp, 0.dp, 28.dp, 28.dp), Arrangement.spacedBy(12.dp)) {
            val day = t.day(Words.dayOf(programme.start))
            Text(
                "${channel.name}, ${t.lower(day)}, ${t.time(programme.start)} – ${t.time(programme.stop)}",
                style = Type.small,
                color = Tint.quiet,
            )
            if (state == When.On) OnAir(programme)
            programme.subtitle?.let { Text(it, style = Type.name) }
            programme.description?.let { Text(it, color = Tint.quiet, lines = 9) }
            Spacer(Modifier.height(4.dp))
            val wide = Modifier.fillMaxWidth()
            if (state == When.On)
                Button(t(R.string.watch_live), { watch(null) }, wide.place("live", true), R.drawable.ic_play, true)
            if (kept)
                Button(
                    t(if (state == When.On) R.string.from_start else R.string.watch),
                    { watch(programme.start + 1) },
                    wide.place("start", state != When.On),
                    if (state == When.On) R.drawable.ic_rotate_ccw else R.drawable.ic_play,
                    main = state != When.On,
                )
            if (state != When.On && !kept) Button(t(R.string.close), leave, wide.place("close", true), main = true)
        }
    }
}
