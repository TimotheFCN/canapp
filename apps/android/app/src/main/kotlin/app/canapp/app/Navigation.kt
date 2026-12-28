package app.canapp.app

import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.navigation3.runtime.NavKey
import app.canapp.api.Kind
import app.canapp.api.Platform as Streaming
import app.canapp.api.Sort
import app.canapp.api.Title
import app.canapp.api.json
import kotlinx.serialization.Serializable

/** Every page. A page about a title is given what its card knew: the name and poster are there at once. */
@Serializable
sealed interface Route : NavKey {
    /** Those of the bar at the top. */
    @Serializable sealed interface Root : Route

    @Serializable data object Home : Root

    @Serializable data object Live : Root

    @Serializable
    data class Browse(
        val kind: Kind,
        val genre: String? = null,
        val platform: Int? = null,
        val sort: Sort = Sort.Popular,
    ) : Root

    @Serializable data class Search(val text: String = "") : Root

    @Serializable data object Settings : Root

    @Serializable data class About(val title: Title) : Route

    @Serializable data class Channel(val title: Title) : Route

    @Serializable data class Platform(val platform: Streaming) : Route

    /** [at]: where to start, as in [app.canapp.api.Request]. */
    @Serializable
    data class Watch(
        val title: Title,
        val season: Int = 0,
        val number: Int = 0,
        val at: Long? = null,
        val version: Long? = null,
    ) : Route
}

/** Home is always under the others. */
class Navigator(routes: List<Route> = listOf(Route.Home)) {
    val stack = mutableStateListOf<Route>().apply { addAll(routes) }

    val current
        get() = stack.last()

    fun open(route: Route) {
        // A page is only once on the way back.
        if (route != Route.Home) stack.remove(route)
        stack.add(route)
    }

    /** Opens the page of a card. */
    fun open(title: Title) = open(if (title.kind == Kind.Live) Route.Watch(title) else Route.About(title))

    fun back() {
        if (stack.size > 1) stack.removeAt(stack.lastIndex)
    }

    /** From the bar: what was open is left. */
    fun root(route: Route.Root) {
        if (route != Route.Home) stack.add(route)
        while (stack.size > (if (route == Route.Home) 1 else 2)) stack.removeAt(1)
    }

    companion object {
        val Saver =
            Saver<Navigator, String>(
                save = { json.encodeToString(it.stack.toList()) },
                restore = { Navigator(json.decodeFromString<List<Route>>(it)) },
            )
    }
}

val LocalNavigator = staticCompositionLocalOf<Navigator> { error("used before a profile is chosen") }

@Composable fun rememberNavigator() = rememberSaveable(saver = Navigator.Saver) { Navigator() }
