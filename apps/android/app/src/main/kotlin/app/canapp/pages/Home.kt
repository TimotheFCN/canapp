package app.canapp.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.AccountKind
import app.canapp.api.Featured
import app.canapp.api.Home as HomeView
import app.canapp.api.Kind
import app.canapp.api.Platform
import app.canapp.api.Resume
import app.canapp.api.Row as HomeRow
import app.canapp.api.Sort
import app.canapp.api.Theme
import app.canapp.api.Title
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.Words
import app.canapp.data.minutesLeft
import app.canapp.data.share
import app.canapp.data.watch
import app.canapp.ui.Backdrop
import app.canapp.ui.Bar
import app.canapp.ui.Card
import app.canapp.ui.Failed
import app.canapp.ui.Line
import app.canapp.ui.LitBy
import app.canapp.ui.LocalImages
import app.canapp.ui.LocalShape
import app.canapp.ui.Message
import app.canapp.ui.OnNow
import app.canapp.ui.Picture
import app.canapp.ui.Poster
import app.canapp.ui.Sheet
import app.canapp.ui.Shelf
import app.canapp.ui.ShelfWaiting
import app.canapp.ui.Text
import app.canapp.ui.Type
import app.canapp.ui.Width
import app.canapp.ui.backdrop
import app.canapp.ui.place
import app.canapp.ui.section
import app.canapp.ui.sized

@Composable
fun Home() {
    val t = LocalWords.current
    val cache = LocalCache.current
    val profile = LocalSession.current.profile
    val home = watch(Queries.home(profile.id))
    val platforms = watch(Queries.platforms(profile.id)).value.orEmpty()
    val view = home.value
    when {
        home.failed -> Failed({ cache.changed("home") })
        view == null -> Waiting()
        view.rows.all { it.titles.isEmpty() } && view.live.isEmpty() -> Empty()
        else -> Rows(view, platforms, t)
    }
}

@Composable
private fun Waiting() {
    val shape = LocalShape.current
    Column(
        Modifier.fillMaxSize().padding(top = if (shape.tv) 300.dp else 80.dp),
        Arrangement.spacedBy(36.dp),
    ) {
        repeat(2) { ShelfWaiting() }
    }
}

@Composable
private fun Empty() {
    val t = LocalWords.current
    val session = LocalSession.current
    val hint =
        when {
            session.profile.child -> null
            session.account.kind == AccountKind.Admin || session.account.mayAddSources -> t(R.string.empty_home_hint)
            else -> t(R.string.empty_home_others)
        }
    Message(t(R.string.empty_home), hint = hint, icon = R.drawable.sofa)
}

@Composable
private fun Rows(home: HomeView, platforms: List<Platform>, t: Words) {
    val shape = LocalShape.current
    val navigator = LocalNavigator.current
    val profile = LocalSession.current.profile
    var asked by remember { mutableStateOf<Resume?>(null) }
    val shown = remember(home) { home.rows.filter { it.titles.isNotEmpty() } }
    // The platforms come after what is popular.
    val before = shown.indexOfLast { it.theme == Theme.Popular } + 1
    val hero = shape.tv && home.featured.isNotEmpty()

    Sections(top = if (hero) 0.dp else shape.top) {
        if (hero) item("hero") { Hero(home.featured) }
        else if (home.featured.isNotEmpty())
            item("hero") {
                Shelf(t(R.string.for_you), home.featured, { it.title.id }, 216.dp) { it, modifier ->
                    Poster(it.title, { navigator.open(it.title) }, modifier)
                }
            }
        if (home.resume.isNotEmpty())
            item("resume") {
                Shelf(t(R.string.keep_watching), home.resume, { it.title.id }, shape.still) { it, modifier ->
                    ResumeCard(it, { navigator.open(it.route()) }, { asked = it }, modifier)
                }
            }
        if (home.live.isNotEmpty())
            item("live") {
                Shelf(
                    t(R.string.on_now),
                    home.live,
                    { it.title.id },
                    shape.still,
                    onMore = { navigator.root(Route.Live) },
                ) { it, modifier ->
                    OnNow(it, profile.id, { navigator.open(it.title) }, modifier)
                }
            }
        if (home.favourites.isNotEmpty()) item("list") { Posters(t(R.string.my_list), home.favourites) }
        suggestions(shown.take(before), t)
        if (platforms.isNotEmpty())
            item("platforms") {
                Shelf(t(R.string.platforms), platforms, { "${it.id}" }, 92.dp) { it, modifier ->
                    Card({ navigator.open(Route.Platform(it)) }, modifier, 1f, it.name) {
                        Picture(it.logo, Modifier.fillMaxSize(), it.name)
                    }
                }
            }
        suggestions(shown.drop(before), t)
    }
    asked?.let { ResumeMenu(it) { asked = null } }
}

private fun LazyListScope.suggestions(rows: List<HomeRow>, t: Words) =
    items(rows, key = { "${it.kind} ${it.theme}" }) { row ->
        val navigator = LocalNavigator.current
        val kind = row.kind ?: Kind.Movie
        val series = kind == Kind.Series
        val rest =
            when (val theme = row.theme) {
                Theme.ForYou,
                is Theme.Because -> null
                Theme.Popular -> Route.Browse(kind)
                Theme.New -> Route.Browse(kind, sort = Sort.Recent)
                is Theme.Genre -> Route.Browse(kind, genre = theme.genre)
            }
        val heading =
            when (val theme = row.theme) {
                Theme.ForYou -> t(R.string.for_you)
                is Theme.Because -> t(R.string.because, theme.name)
                Theme.Popular -> t(if (series) R.string.popular_series else R.string.popular_films)
                Theme.New -> t(if (series) R.string.new_series else R.string.new_films)
                is Theme.Genre -> t.genreRow(theme.genre, series)
            }
        Posters(heading, row.titles, rest?.let { { navigator.open(it) } })
    }

@Composable
fun Posters(heading: String, titles: List<Title>, onMore: (() -> Unit)? = null, chosen: (Title) -> Unit = {}) {
    val navigator = LocalNavigator.current
    Shelf(heading, titles, { it.id }, LocalShape.current.poster, onMore = onMore) { it, modifier ->
        val open = {
            chosen(it)
            navigator.open(it)
        }
        Poster(it, open, modifier)
    }
}

/** What is worth watching: the poster with the focus is the one that the page shows. */
@Composable
private fun Hero(featured: List<Featured>) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val navigator = LocalNavigator.current
    val images = LocalImages.current
    val context = LocalContext.current
    var index by rememberSaveable { mutableIntStateOf(0) }
    val (title, details) = featured.getOrElse(index) { featured.first() }.let { it.title to it.details }
    LitBy(sized(details.backdrop, Width.Small))
    LaunchedEffect(featured) {
        for (one in featured) sized(one.details.backdrop, Width.Large)?.let { images.enqueue(backdrop(context, it)) }
    }
    Box(Modifier.fillMaxWidth().height(468.dp).section()) {
        Backdrop(sized(details.backdrop, Width.Large), Modifier.align(Alignment.TopEnd).size(720.dp, 405.dp))
        Column(Modifier.align(Alignment.BottomStart).padding(horizontal = shape.edge)) {
            Column(Modifier.width(480.dp)) {
                Text(title.name, style = Type.title, lines = 2)
                Spacer(Modifier.height(10.dp))
                val length = details.minutes?.takeIf { title.kind == Kind.Movie }?.let(t::minutes)
                Facts(listOf(title.year?.toString(), length) + details.genres.take(2).map(t::genre))
                Spacer(Modifier.height(10.dp))
                Text(details.plot.orEmpty(), Modifier.height(69.dp), lines = 3)
            }
            Spacer(Modifier.height(22.dp))
            Row(Modifier.focusRestorer(), Arrangement.spacedBy(18.dp)) {
                featured.forEachIndexed { i, one ->
                    Card(
                        { navigator.open(one.title) },
                        Modifier.width(86.dp)
                            .onFocusChanged { if (it.isFocused) index = i }
                            .place("hero ${one.title.id}", first = i == 0),
                        2 / 3f,
                        name = null,
                    ) {
                        Picture(sized(one.title.image, Width.Small), Modifier.fillMaxSize(), one.title.name)
                    }
                }
            }
        }
    }
}

/** In one line, what a title is. */
@Composable
fun Facts(of: List<String?>, modifier: Modifier = Modifier) =
    Row(modifier, Arrangement.spacedBy(16.dp)) {
        for (fact in of) if (fact != null) Text(fact, style = Type.name, lines = 1)
    }

private fun Resume.route() = Route.Watch(title, watch.season, watch.number, watch.position.toLong())

@Composable
private fun ResumeCard(resume: Resume, open: () -> Unit, more: () -> Unit, modifier: Modifier) {
    val t = LocalWords.current
    val (title, watch) = resume
    // The next episode of a series has not begun: nothing is known of its length.
    val left = if (watch.position > 0) t.left(watch.minutesLeft) else null
    val episode = if (watch.number > 0) t.episodeShort(watch.season, watch.number) else null
    Card(
        open,
        modifier,
        16 / 9f,
        title.name,
        listOfNotNull(episode, left).joinToString(", "),
        onLongClick = more,
    ) {
        Picture(sized(title.wide ?: title.image, Width.Middle), Modifier.fillMaxSize(), title.name)
        if (left != null)
            Bar(watch.share, Modifier.align(Alignment.BottomCenter).padding(8.dp).fillMaxWidth().height(4.dp))
    }
}

/** What can be done with something to continue. */
@Composable
private fun ResumeMenu(resume: Resume, close: () -> Unit) {
    val t = LocalWords.current
    val session = LocalSession.current
    val navigator = LocalNavigator.current
    Sheet(resume.title.name, close) { leave ->
        Column(Modifier.padding(12.dp, 4.dp, 12.dp, 24.dp)) {
            Line(
                t(R.string.resume),
                {
                    close()
                    navigator.open(resume.route())
                },
                Modifier.place("resume", true),
            )
            Line(
                t(R.string.more),
                {
                    close()
                    navigator.open(resume.title)
                },
                Modifier.place("more"),
            )
            Line(
                t(R.string.remove),
                {
                    session.forget(resume.title.id)
                    leave()
                },
                Modifier.place("remove"),
            )
        }
    }
}
