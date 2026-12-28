package app.canapp.pages

import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Kind
import app.canapp.api.Sort
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.app.Scrolls
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.browse
import app.canapp.data.watch
import app.canapp.ui.Choice
import app.canapp.ui.Failed
import app.canapp.ui.LitBy
import app.canapp.ui.LocalShape
import app.canapp.ui.Menu
import app.canapp.ui.Message
import app.canapp.ui.Pick
import app.canapp.ui.Pinned
import app.canapp.ui.Poster
import app.canapp.ui.Text
import app.canapp.ui.Type
import app.canapp.ui.place

private enum class Filter {
    Genre,
    Sort,
    Platform,
}

/** All the films, or all the series. */
@Composable
fun Browse(route: Route.Browse) {
    val t = LocalWords.current
    val cache = LocalCache.current
    val shape = LocalShape.current
    val session = LocalSession.current
    val navigator = LocalNavigator.current
    val profile = session.profile.id
    val kind = route.kind
    var genre by rememberSaveable { mutableStateOf(route.genre) }
    var sort by rememberSaveable { mutableStateOf(route.sort) }
    var platform by rememberSaveable { mutableStateOf(route.platform) }
    var asking by remember { mutableStateOf<Filter?>(null) }
    val genres = watch(Queries.genres(profile, kind)).value.orEmpty()
    val platforms = watch(Queries.platforms(profile, kind)).value.orEmpty()
    val query = Queries.browse(profile, kind, genre, platform, sort)
    val asked = watch(query)
    val titles = asked.value
    LitBy(platforms.find { it.id == platform }?.logo)

    // Another list starts at its top.
    val grid = androidx.compose.runtime.key(query.key) { rememberLazyGridState() }
    val near by
        remember(grid) {
            derivedStateOf {
                grid.layoutInfo.run {
                    totalItemsCount > 1 && (visibleItemsInfo.lastOrNull()?.index ?: 0) > totalItemsCount - 30
                }
            }
        }
    if (near && titles != null && titles.size % Queries.PAGE == 0)
        LaunchedEffect(query.key, titles.size) {
            val next = runCatching { session.server.browse(profile, kind, genre, platform, sort, titles.size) }
            next.getOrNull()?.let { cache.put(query, titles + it) }
        }
    Scrolls(grid, { grid.firstVisibleItemIndex > 0 || grid.firstVisibleItemScrollOffset > 20 }) {
        grid.animateScrollToItem(0)
    }

    val pinned =
        with(LocalDensity.current) {
            remember(grid) {
                Pinned(48.dp.toPx(), shape.top.toPx()) {
                    grid.run {
                        if (firstVisibleItemIndex > 0) Float.MAX_VALUE else firstVisibleItemScrollOffset.toFloat()
                    }
                }
            }
        }
    CompositionLocalProvider(LocalBringIntoViewSpec provides if (shape.tv) pinned else LocalBringIntoViewSpec.current) {
        LazyVerticalGrid(
            if (shape.tv) GridCells.Fixed(6) else GridCells.Adaptive(104.dp),
            (if (shape.tv) Modifier else Modifier.statusBarsPadding()).fillMaxSize(),
            grid,
            contentPadding = PaddingValues(shape.edge, shape.top, shape.edge, shape.bottom),
            horizontalArrangement = Arrangement.spacedBy(if (shape.tv) 24.dp else 12.dp),
            verticalArrangement = Arrangement.spacedBy(if (shape.tv) 26.dp else 18.dp),
        ) {
            item("choices", { GridItemSpan(maxLineSpan) }) {
                Row(
                    Modifier.fillMaxWidth().padding(bottom = 4.dp),
                    Arrangement.spacedBy(10.dp),
                    Alignment.CenterVertically,
                ) {
                    @Composable
                    fun Ask(label: Int, value: String?, what: Filter) =
                        Pick(
                            t(label),
                            value ?: t(R.string.all),
                            { asking = what },
                            Modifier.weight(1f, fill = false).place("$what", first = what == Filter.Genre),
                        )
                    if (!shape.tv) return@Row
                    Ask(R.string.genre, genre?.let(t::genre), Filter.Genre)
                    if (platforms.isNotEmpty())
                        Ask(R.string.platform, platforms.find { it.id == platform }?.name, Filter.Platform)
                    Ask(R.string.sort_by, t(sort.text), Filter.Sort)
                }
                if (!shape.tv)
                    PhoneChoices(
                        t(if (kind == Kind.Movie) R.string.films else R.string.series),
                        genre?.let(t::genre) ?: t(R.string.all),
                        t(sort.text),
                        platforms.find { it.id == platform }?.name,
                    ) {
                        asking = it
                    }
            }
            when {
                asked.failed ->
                    item("failed", { GridItemSpan(maxLineSpan) }) {
                        Failed({ cache.changed("browse") }, Modifier.height(300.dp))
                    }
                titles?.isEmpty() == true ->
                    item("nothing", { GridItemSpan(maxLineSpan) }) {
                        Message(t(R.string.nothing_here), Modifier.height(300.dp), icon = R.drawable.ic_search)
                    }
                titles != null ->
                    itemsIndexed(titles, key = { _, it -> it.id }) { _, it ->
                        Poster(it, { navigator.open(it) }, Modifier.place(it.id))
                    }
            }
        }
    }

    val close = { asking = null }
    val all = Choice(null, t(R.string.all))
    when (asking) {
        null -> Unit
        Filter.Genre ->
            Menu(
                t(R.string.genre),
                listOf(all) + genres.map { Choice(it.id, t.genre(it.id)) },
                genre,
                { genre = it },
                close,
            )
        Filter.Sort -> Menu(t(R.string.sort_by), SORTS.map { Choice(it, t(it.text)) }, sort, { sort = it }, close)
        Filter.Platform ->
            Menu(
                t(R.string.platform),
                listOf(all) + platforms.map { Choice(it.id, it.name) },
                platform,
                { platform = it },
                close,
            )
    }
}

private val SORTS = listOf(Sort.Popular, Sort.Recent, Sort.Name)

private val Sort.text
    get() =
        when (this) {
            Sort.Popular -> R.string.popular
            Sort.Recent -> R.string.recent
            Sort.Name -> R.string.alphabetical
        }

/** Under the name of the page, what is chosen without its question: there is less room. */
@Composable
private fun PhoneChoices(name: String, genre: String, sort: String, platform: String?, ask: (Filter) -> Unit) =
    androidx.compose.foundation.layout.Column {
        val t = LocalWords.current
        Text(name, Modifier.padding(bottom = 12.dp), Type.page)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((what, value) in
                listOf(
                    Filter.Genre to genre,
                    Filter.Sort to sort,
                    Filter.Platform to (platform ?: t(R.string.platforms)),
                )) app.canapp.ui.Pressable(
                { ask(what) },
                Modifier.weight(1f, fill = false),
                padding = PaddingValues(horizontal = 14.dp),
            ) {
                Text(value, style = Type.button, color = it.text, lines = 1)
            }
        }
    }
