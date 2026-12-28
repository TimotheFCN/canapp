package app.canapp.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Channel
import app.canapp.api.EpisodeCard
import app.canapp.api.Kind
import app.canapp.api.Title
import app.canapp.api.Watch
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.finished
import app.canapp.data.seasonsOf
import app.canapp.data.share
import app.canapp.data.watch
import app.canapp.pages.ChannelLine
import app.canapp.pages.Facts
import app.canapp.pages.Instead
import app.canapp.pages.People
import app.canapp.pages.Posters
import app.canapp.ui.Bar
import app.canapp.ui.Choice
import app.canapp.ui.Choices
import app.canapp.ui.LocalShape
import app.canapp.ui.Picture
import app.canapp.ui.Pressable
import app.canapp.ui.Round
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.Width
import app.canapp.ui.sized

/** Under the buttons of a phone held upright: what else there is to watch. */
@Composable
fun Below(theatre: Theatre, around: Around) {
    val playback = theatre.playback
    val title = playback.wanted.title
    when (title.kind) {
        Kind.Live -> {
            val t = LocalWords.current
            // It stays from one channel to the next.
            var zapping by rememberSaveable { mutableStateOf(false) }
            val beside = theatre.beside(title.id)
            val begin = beside.indexOfFirst { it.title.id == title.id }
            val list = rememberLazyListState((begin - 1).coerceAtLeast(0))
            val channels = @Composable { Channels(beside, title.id, list) { theatre.change(Route.Watch(it)) } }
            val instead = Instead(t(R.string.channels), zapping, { zapping = it }, channels)
            if (title.guide == null) channels()
            else
                key(title.id) {
                    val programme = (around as? Days)?.programme
                    val at = remember(programme) { programme?.start?.toDouble() ?: playback.time }
                    PlayedProgrammes(playback, at, instead.takeIf { beside.size > 1 })
                }
        }
        Kind.Series -> key(title.id) { Episodes(theatre) }
        Kind.Movie -> Film(title)
    }
}

@Composable
private fun Channels(channels: List<Channel>, current: String, list: LazyListState, change: (Title) -> Unit) {
    val edge = LocalShape.current.edge
    LazyColumn(
        Modifier.fillMaxSize(),
        list,
        contentPadding = PaddingValues(edge - 10.dp, 0.dp, edge - 10.dp, LocalShape.current.bottom),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        items(channels, key = { it.title.id }) { channel ->
            val here = channel.title.id == current
            Pressable(
                { if (!here) change(channel.title) },
                Modifier.fillMaxWidth(),
                rest = if (here) Tint.fill else Color.Transparent,
                padding = PaddingValues(10.dp),
            ) {
                ChannelLine(channel, null, it)
            }
        }
    }
}

@Composable
private fun Episodes(theatre: Theatre) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val profile = LocalSession.current.profile.id
    val (title, season, number) = theatre.playback.wanted
    val all = watch(Queries.episodes(profile, title.id)).value?.episodes.orEmpty()
    val watched = watch(Queries.title(profile, title.id)).value?.watched.orEmpty()
    if (all.isEmpty()) return
    val seasons = remember(all) { seasonsOf(all) }
    var chosen by rememberSaveable(season) { mutableStateOf(season) }
    val shown = remember(all, chosen) { all.filter { it.season == chosen } }
    Column {
        if (seasons.size > 1) Choices(seasons.map { Choice(it, t.season(it)) }, chosen, { chosen = it })
        else Text(t(R.string.episodes), Modifier.padding(horizontal = shape.edge), Type.heading)
        Spacer(Modifier.height(10.dp))
        key(chosen) {
            val begin = shown.indexOfFirst { it.season == season && it.number == number }
            LazyColumn(
                Modifier.fillMaxSize(),
                rememberLazyListState((begin - 1).coerceAtLeast(0)),
                contentPadding = PaddingValues(shape.edge - 10.dp, 0.dp, shape.edge - 10.dp, shape.bottom),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                items(shown, key = { it.number }) { one ->
                    val seen = watched.find { it.season == one.season && it.number == one.number }
                    val at = seen?.takeIf { !it.finished }?.position?.toLong()
                    val here = one.season == season && one.number == number
                    OneEpisode(one, seen, here) {
                        if (!here) theatre.change(Route.Watch(title, one.season, one.number, at))
                    }
                }
            }
        }
    }
}

@Composable
private fun OneEpisode(episode: EpisodeCard, seen: Watch?, here: Boolean, open: () -> Unit) {
    val t = LocalWords.current
    Pressable(
        open,
        Modifier.fillMaxWidth(),
        rest = if (here) Tint.fill else Color.Transparent,
        padding = PaddingValues(10.dp),
    ) { surface ->
        Box(Modifier.align(Alignment.Top).width(120.dp).aspectRatio(16 / 9f).clip(Round.card)) {
            Picture(sized(episode.image, Width.Small), Modifier.fillMaxSize())
            if (seen != null)
                Bar(seen.share, Modifier.align(Alignment.BottomCenter).padding(6.dp).fillMaxWidth().height(4.dp))
        }
        Column(Modifier.weight(1f).padding(start = 14.dp)) {
            val name = episode.name?.let { "${episode.number}. $it" } ?: t.episode(episode.number)
            Text(name, style = Type.name, color = surface.text, lines = 2)
            episode.minutes
                ?.takeIf { it > 0 }
                ?.let { Text(t.minutes(it), style = Type.small, color = surface.quiet, lines = 1) }
            if (here) episode.plot?.let { Text(it, style = Type.small, color = surface.quiet, lines = 3) }
        }
    }
}

@Composable
private fun Film(title: Title) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val profile = LocalSession.current.profile.id
    val details = watch(Queries.title(profile, title.id)).value?.details ?: return
    val similar = watch(Queries.similar(profile, title.id)).value.orEmpty()
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(top = 4.dp, bottom = shape.bottom),
        verticalArrangement = Arrangement.spacedBy(24.dp),
    ) {
        item("about") {
            Column(Modifier.padding(horizontal = shape.edge), Arrangement.spacedBy(10.dp)) {
                Facts(
                    listOf(title.year?.toString(), details.minutes?.let(t::minutes), details.age?.let(t::age)) +
                        details.genres.take(3).map(t::genre),
                )
                details.plot?.let { Text(it) }
            }
        }
        if (details.director != null || details.cast.isNotEmpty())
            item("people") { People(details.director, details.cast.take(6)) }
        if (similar.isNotEmpty()) item("similar") { Posters(t(R.string.similar), similar) }
    }
}
