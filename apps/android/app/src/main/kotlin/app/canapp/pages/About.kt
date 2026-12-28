package app.canapp.pages

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import app.canapp.R
import app.canapp.api.EpisodeCard
import app.canapp.api.Kind
import app.canapp.api.Page
import app.canapp.api.Refused
import app.canapp.api.Title
import app.canapp.api.Watch
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.finished
import app.canapp.data.minutesLeft
import app.canapp.data.seasonsOf
import app.canapp.data.share
import app.canapp.data.upNext
import app.canapp.data.watch
import app.canapp.ui.Backdrop
import app.canapp.ui.Bar
import app.canapp.ui.Button
import app.canapp.ui.Card
import app.canapp.ui.Choice
import app.canapp.ui.Choices
import app.canapp.ui.Failed
import app.canapp.ui.LitBy
import app.canapp.ui.LocalShape
import app.canapp.ui.Message
import app.canapp.ui.Picture
import app.canapp.ui.PlatformLogo
import app.canapp.ui.Pressable
import app.canapp.ui.Round
import app.canapp.ui.Shelf
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.Width
import app.canapp.ui.beginIf
import app.canapp.ui.place
import app.canapp.ui.section
import app.canapp.ui.sized

/** A film or series. [known]: what the card that was pressed knew. */
@Composable
fun About(known: Title) {
    val t = LocalWords.current
    val cache = LocalCache.current
    val profile = LocalSession.current.profile
    val asked = watch(Queries.title(profile.id, known.id))
    val page = asked.value
    val title = page?.title ?: known
    val film = title.kind == Kind.Movie
    val similar = watch(Queries.similar(profile.id, known.id)).value.orEmpty()
    LitBy(sized(title.image, Width.Small))
    if (asked.failed) {
        if ((asked.error as? Refused)?.status == 404) Message(t(R.string.not_found))
        else Failed({ cache.changed("title") })
        return
    }
    Sections(top = 0.dp, under = true) {
        item("about") { Top(title, page) }
        if (!film) item("episodes") { Episodes(title, page?.watched.orEmpty()) }
        if (page != null && page.details.run { director != null || cast.isNotEmpty() })
            item("people") { People(page.details.director, page.details.cast.take(6)) }
        if (!page?.platforms.isNullOrEmpty()) item("platforms") { Platforms(page) }
        if (similar.isNotEmpty()) item("similar") { Posters(t(R.string.similar), similar) }
    }
}

@Composable
private fun Top(title: Title, page: Page?) {
    val shape = LocalShape.current
    val backdrop = sized(page?.details?.backdrop, Width.Large)
    if (shape.tv)
        Box(Modifier.fillMaxWidth().heightIn(min = 424.dp).section()) {
            Backdrop(backdrop, Modifier.align(Alignment.TopEnd).size(720.dp, 405.dp))
            Row(Modifier.padding(start = shape.edge, top = 60.dp, end = shape.edge)) {
                Picture(
                    sized(title.image, Width.Middle),
                    Modifier.width(184.dp).aspectRatio(2 / 3f).clip(Round.card),
                    title.name,
                )
                Spacer(Modifier.width(32.dp))
                Column(Modifier.weight(1f)) { Told(title, page) }
            }
        }
    else
        Column {
            // Held sideways, the title stays on the screen.
            val screen = LocalWindowInfo.current.containerDpSize
            Picture(
                backdrop ?: sized(title.wide ?: title.image, Width.Large),
                Modifier.fillMaxWidth().height(min(screen.width * 10 / 16, screen.height * 0.45f)),
            )
            Column(Modifier.padding(horizontal = shape.edge, vertical = 20.dp)) { Told(title, page) }
        }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Told(title: Title, page: Page?) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val session = LocalSession.current
    val film = title.kind == Kind.Movie
    val details = page?.details
    val started = page?.watched?.firstOrNull { film && it.position > 30 && !it.finished }
    var choosing by remember { mutableStateOf(false) }

    Text(title.name, style = if (shape.tv) Type.title else Type.page, lines = 2)
    Spacer(Modifier.height(12.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(18.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val length = details?.minutes?.takeIf { film }?.let(t::minutes)
        Facts(
            listOf(title.year?.toString(), length, details?.age?.let(t::age)) +
                details?.genres.orEmpty().take(3).map(t::genre),
        )
        Marks(marksOf(page?.versions.orEmpty(), session.profile.market, t))
    }
    Spacer(Modifier.height(14.dp))
    // Room for it before it is there, so that the buttons do not move.
    Text(
        details?.plot.orEmpty(),
        if (shape.tv) Modifier.size(540.dp, 92.dp) else Modifier,
        lines = if (shape.tv) 4 else 7,
    )
    Spacer(Modifier.height(18.dp))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        val navigator = LocalNavigator.current
        if (film) {
            Button(
                t(if (started != null) R.string.resume else R.string.watch),
                { navigator.open(Route.Watch(title, at = started?.position?.toLong())) },
                Modifier.place("watch", first = true),
                R.drawable.ic_play,
                main = true,
            )
            if (started != null)
                Button(
                    t(R.string.from_start),
                    { navigator.open(Route.Watch(title, at = 0)) },
                    Modifier.place("start"),
                    R.drawable.ic_rotate_ccw,
                )
        } else NextUp(title, page?.watched)
        val kept = page?.favourite == true
        Button(
            t(if (kept) R.string.in_list else R.string.add_to_list),
            { session.favourite(title.id, !kept) },
            Modifier.place("list"),
            if (kept) R.drawable.ic_check else R.drawable.ic_plus,
            enabled = page != null,
        )
        if (film && page != null && page.versions.size > 1)
            Button(
                t(R.string.language_and_quality),
                { choosing = true },
                Modifier.place("versions"),
                R.drawable.ic_languages,
            )
    }
    if (started != null) {
        Spacer(Modifier.height(16.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Bar(started.share, Modifier.width(220.dp).height(4.dp))
            Spacer(Modifier.width(14.dp))
            Text(t.left(started.minutesLeft), style = Type.small, color = Tint.quiet)
        }
    }
    if (choosing) Versions(title, page!!.versions, started?.position) { choosing = false }
}

@Composable
private fun Marks(of: List<String>) =
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (mark in of) Text(
            mark,
            Modifier.border(1.dp, Tint.fillMost, RoundedCornerShape(5.dp)).padding(horizontal = 6.dp),
            Type.small,
            lines = 1,
        )
    }

/** The episode to go on with. */
@Composable
private fun NextUp(title: Title, watched: List<Watch>?) {
    val t = LocalWords.current
    val navigator = LocalNavigator.current
    val episodes = watch(Queries.episodes(LocalSession.current.profile.id, title.id)).value
    val next = remember(episodes, watched) { watched?.let { upNext(episodes?.episodes.orEmpty(), it) } }
    if (next == null && episodes?.complete == true) return
    val which = next?.takeIf { !watched.isNullOrEmpty() }?.let { t.episodeShort(it.episode.season, it.episode.number) }
    val verb = t(if (next != null && next.at > 0) R.string.resume else R.string.watch)
    Button(
        listOfNotNull(verb, which).joinToString(" "),
        { next?.run { navigator.open(Route.Watch(title, episode.season, episode.number, at.toLong())) } },
        Modifier.place("watch", first = true),
        R.drawable.ic_play,
        main = true,
    )
}

@Composable
private fun Episodes(title: Title, watched: List<Watch>) {
    val t = LocalWords.current
    val cache = LocalCache.current
    val shape = LocalShape.current
    val navigator = LocalNavigator.current
    val asked = watch(Queries.episodes(LocalSession.current.profile.id, title.id))
    val all = asked.value?.episodes.orEmpty()
    if (asked.failed || (asked.value?.complete == true && all.isEmpty()))
        return Failed({ cache.changed("episodes") }, Modifier.height(240.dp).section(), t(R.string.no_episodes))
    if (all.isEmpty()) return
    val seasons = remember(all) { seasonsOf(all) }
    val next = remember(all, watched) { upNext(all, watched)?.episode }
    var chosen by rememberSaveable { mutableStateOf<Int?>(null) }
    val season = chosen ?: next?.season ?: seasons.first()
    val shown = remember(all, season) { all.filter { it.season == season } }
    var told by remember(season) { mutableStateOf<EpisodeCard?>(null) }

    Column(Modifier.section()) {
        if (seasons.size > 1) {
            Choices(seasons.map { Choice(it, t.season(it)) }, season, { chosen = it }, name = "season")
            Spacer(Modifier.height(18.dp))
        }
        androidx.compose.runtime.key(season) {
            Shelf(
                if (seasons.size > 1) null else t(R.string.episodes),
                shown,
                { "${it.season} ${it.number}" },
                shape.still,
                start = shown.indexOf(next).coerceAtLeast(0),
            ) { it, modifier ->
                val seen = watched.find { w -> w.season == it.season && w.number == it.number }
                val at = seen?.takeIf { w -> !w.finished }?.position?.toLong()
                EpisodeStill(
                    it,
                    seen,
                    { navigator.open(Route.Watch(title, it.season, it.number, at)) },
                    modifier.onFocusChanged { state -> if (state.isFocused) told = it },
                )
            }
        }
        if (shape.tv)
            Text(
                told?.plot.orEmpty(),
                Modifier.padding(start = shape.edge, top = 12.dp).widthIn(max = 640.dp).height(46.dp),
                color = Tint.quiet,
                lines = 2,
            )
    }
}

@Composable
private fun EpisodeStill(episode: EpisodeCard, seen: Watch?, open: () -> Unit, modifier: Modifier) {
    val t = LocalWords.current
    Card(
        open,
        modifier,
        16 / 9f,
        episode.name?.let { "${episode.number}. $it" } ?: t.episode(episode.number),
        episode.minutes?.takeIf { it > 0 }?.let(t::minutes),
    ) {
        Picture(sized(episode.image, Width.Middle), Modifier.fillMaxSize())
        if (seen != null)
            Bar(seen.share, Modifier.align(Alignment.BottomCenter).padding(8.dp).fillMaxWidth().height(4.dp))
    }
}

/** Leads to what else these people made. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun People(director: String?, cast: List<String>) {
    val t = LocalWords.current
    val navigator = LocalNavigator.current
    Titled(t(R.string.cast)) {
        cast.forEachIndexed { i, name ->
            Button(name, { navigator.open(Route.Search(name)) }, Modifier.beginIf(i == 0, it).place("cast $name"))
        }
        if (director != null)
            Pressable(
                { navigator.open(Route.Search(director)) },
                Modifier.beginIf(cast.isEmpty(), it).place("director"),
                rest = Tint.fillMore,
            ) {
                Text(t(R.string.directed_by), style = Type.small, color = it.quiet)
                Spacer(Modifier.width(8.dp))
                Text(director, style = Type.button, color = it.text)
            }
    }
}

@Composable
private fun Platforms(page: Page) {
    val t = LocalWords.current
    val navigator = LocalNavigator.current
    Titled(t(if (page.platforms.size > 1) R.string.platforms else R.string.platform)) {
        for (platform in page.platforms) Pressable(
            { navigator.open(Route.Platform(platform)) },
            Modifier.beginIf(platform == page.platforms.first(), it).place("platform ${platform.id}"),
        ) {
            PlatformLogo(platform, 28.dp)
            Spacer(Modifier.width(10.dp))
            Text(platform.name, style = Type.button, color = it.text)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Titled(heading: String, content: @Composable (begin: FocusRequester) -> Unit) {
    val begin = remember { FocusRequester() }
    Column(Modifier.section().padding(horizontal = LocalShape.current.edge)) {
        Text(heading, style = Type.heading)
        Spacer(Modifier.height(14.dp))
        FlowRow(
            Modifier.focusRestorer(begin),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            content(begin)
        }
    }
}
