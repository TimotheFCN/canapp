package app.canapp.app

import androidx.activity.compose.BackHandler
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import app.canapp.R
import app.canapp.api.Kind
import app.canapp.data.LocalWords
import app.canapp.pages.About
import app.canapp.pages.Browse
import app.canapp.pages.ChannelPage
import app.canapp.pages.Home
import app.canapp.pages.Live
import app.canapp.pages.PlatformPage
import app.canapp.pages.Search
import app.canapp.pages.Settings
import app.canapp.player.Player
import app.canapp.ui.Avatar
import app.canapp.ui.Icon
import app.canapp.ui.LocalPageFocus
import app.canapp.ui.LocalShape
import app.canapp.ui.PageFocus
import app.canapp.ui.Pressable
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.rememberPageFocus
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What the bar at the top and the page under it know about each other. */
class ShellState {
    /** Of the page that is shown. */
    var focus: PageFocus? = null
    var scroll by mutableStateOf<Scroll?>(null)
    var inBar by mutableStateOf(false)
    /** Someone pressed a place in the bar: they want to be in the page that opens. */
    var entering = false

    val scrolled by derivedStateOf { scroll?.away?.invoke() == true }

    /** How a page scrolls: whether it is away from its top, and the way back. */
    class Scroll(val away: () -> Boolean, val toTop: suspend () -> Unit)
}

private val LocalShell = staticCompositionLocalOf { ShellState() }

/** Tells the bar how the page moves: it leaves when the page does. */
@Composable
fun Scrolls(key: Any, away: () -> Boolean, toTop: suspend () -> Unit) {
    val shell = LocalShell.current
    DisposableEffect(shell, key) {
        val scroll = ShellState.Scroll(away, toTop)
        shell.scroll = scroll
        onDispose { if (shell.scroll === scroll) shell.scroll = null }
    }
}

private class Place(val route: Route.Root, val text: Int, val icon: Int)

private val PLACES =
    listOf(
        Place(Route.Home, R.string.home, R.drawable.ic_house),
        Place(Route.Live, R.string.live, R.drawable.ic_tv),
        Place(Route.Browse(Kind.Movie), R.string.films, R.drawable.ic_clapperboard),
        Place(Route.Browse(Kind.Series), R.string.series, R.drawable.ic_library),
        Place(Route.Search(), R.string.search, R.drawable.ic_search),
    )

/** Where a page belongs: a film is among the films, wherever one comes from. */
private fun placeOf(route: Route): Route.Root =
    when (route) {
        is Route.Browse -> Route.Browse(route.kind)
        is Route.Search -> Route.Search()
        is Route.Root -> route
        is Route.Platform -> Route.Home
        is Route.Channel -> Route.Live
        is Route.About -> Route.Browse(route.title.kind)
        is Route.Watch -> if (route.title.kind == Kind.Live) Route.Live else Route.Browse(route.title.kind)
    }

/** The pages, and the ways to them: a bar at the top of a television, places at the bottom of a phone. */
@Composable
fun Shell() {
    val navigator = rememberNavigator()
    val shell = remember { ShellState() }
    val tv = LocalShape.current.tv
    val child = LocalSession.current.profile.child
    // Nothing says which channels are for children.
    val places = if (child) PLACES.filter { it.route != Route.Live } else PLACES
    CompositionLocalProvider(LocalNavigator provides navigator, LocalShell provides shell) {
        Box(Modifier.fillMaxSize()) {
            Pages(navigator, shell)
            if (tv) TopBar(places, navigator, shell)
            else if (navigator.current !is Route.Watch) Tabs(places, navigator, Modifier.align(Alignment.BottomCenter))
        }
    }
}

@Composable
private fun Pages(navigator: Navigator, shell: ShellState) {
    val tv = LocalShape.current.tv
    val change = fadeIn(tween(180)) togetherWith fadeOut(tween(120))
    val cut = EnterTransition.None togetherWith ExitTransition.None
    NavDisplay(
        navigator.stack,
        onBack = navigator::back,
        entryDecorators = listOf(rememberSaveableStateHolderNavEntryDecorator()),
        transitionSpec = { if (tv) cut else change },
        popTransitionSpec = { if (tv) cut else change },
        predictivePopTransitionSpec = { change },
    ) { route ->
        NavEntry(route) {
            val focus = rememberPageFocus(takes = tv && (shell.entering || !shell.inBar))
            DisposableEffect(focus) {
                shell.focus = focus
                shell.entering = false
                onDispose { if (shell.focus === focus) shell.focus = null }
            }
            CompositionLocalProvider(LocalPageFocus provides focus) { Page(route) }
        }
    }
}

@Composable
private fun Page(route: Route) =
    when (route) {
        Route.Home -> Home()
        Route.Live -> Live()
        is Route.Browse -> Browse(route)
        is Route.Search -> Search(route.text)
        Route.Settings -> Settings()
        is Route.About -> About(route.title)
        is Route.Channel -> ChannelPage(route.title)
        is Route.Platform -> PlatformPage(route.platform)
        is Route.Watch -> Player(route)
    }

/** How long the focus stays on a place before its page opens: who passes by does not ask for it. */
private const val STAYS = 220L

@Composable
private fun TopBar(places: List<Place>, navigator: Navigator, shell: ShellState) {
    val t = LocalWords.current
    val scope = rememberCoroutineScope()
    val profile = LocalSession.current.profile
    val root = navigator.current as? Route.Root
    val there = root != null && !shell.scrolled
    val here = placeOf(navigator.current)
    val requesters = remember(places) { (places.map { it.route } + Route.Settings).associateWith { FocusRequester() } }

    // From the page to the bar, from the bar to Home, and from there out of the app. What was opened from another page
    // goes back to it.
    val ofBar = root == here && navigator.stack.size <= 2
    BackHandler(ofBar && !(shell.inBar && here == Route.Home)) {
        if (shell.inBar) {
            navigator.root(Route.Home)
            requesters.getValue(Route.Home).requestFocus()
        } else
            scope.launch {
                shell.scroll?.toTop?.invoke()
                requesters[here]?.requestFocus()
            }
    }

    @Composable
    fun Entrance(route: Route.Root, content: @Composable (Modifier, () -> Unit) -> Unit) {
        var on by remember { mutableStateOf(false) }
        if (on)
            LaunchedEffect(Unit) {
                delay(STAYS)
                if (placeOf(navigator.current) != route) navigator.root(route)
            }
        val enter: () -> Unit = {
            if (here == route) shell.focus?.enter()
            else {
                shell.entering = true
                navigator.root(route)
            }
        }
        val modifier =
            Modifier.focusRequester(requesters.getValue(route))
                .focusProperties { canFocus = there }
                .onFocusChanged { on = it.isFocused }
                .onPreviewKeyEvent {
                    (it.key == Key.DirectionDown).also { down -> if (down && it.type == KeyEventType.KeyDown) enter() }
                }
        content(modifier, enter)
    }

    val away by animateFloatAsState(if (there) 0f else 1f, tween(200))
    Row(
        Modifier.fillMaxWidth()
            .height(84.dp)
            .graphicsLayer {
                translationY = -away * size.height
                alpha = 1 - away
            }
            .onFocusChanged { shell.inBar = it.hasFocus }
            .focusProperties { onEnter = { requesters[here]?.requestFocus() } }
            .focusGroup()
            .padding(horizontal = LocalShape.current.edge),
        Arrangement.spacedBy(4.dp),
        Alignment.CenterVertically,
    ) {
        Image(painterResource(R.drawable.sofa), null, Modifier.size(28.dp, 17.dp))
        Text("Canapp", Modifier.padding(start = 10.dp, end = 22.dp), Type.heading)
        for (place in places) Entrance(place.route) { modifier, enter ->
            Pressable(
                enter,
                modifier,
                chosen = here == place.route,
                rest = androidx.compose.ui.graphics.Color.Transparent,
                padding = PaddingValues(horizontal = 16.dp, vertical = 9.dp),
            ) {
                Text(t(place.text), style = Type.button, color = it.text, lines = 1)
            }
        }
        Spacer(Modifier.weight(1f))
        Entrance(Route.Settings) { modifier, enter ->
            Pressable(
                enter,
                modifier,
                chosen = here == Route.Settings,
                rest = androidx.compose.ui.graphics.Color.Transparent,
                padding = PaddingValues(start = 7.dp, end = 15.dp),
            ) {
                Avatar(profile.name, profile.colour, 30.dp)
                Spacer(Modifier.width(9.dp))
                Text(profile.name, style = Type.button, color = it.text, lines = 1)
            }
        }
    }
}

@Composable
private fun Tabs(places: List<Place>, navigator: Navigator, modifier: Modifier) {
    val t = LocalWords.current
    val profile = LocalSession.current.profile
    val here = placeOf(navigator.current)
    Row(modifier.fillMaxWidth().background(Tint.panel).navigationBarsPadding().height(64.dp)) {
        @Composable
        fun Tab(route: Route.Root, text: String, icon: @Composable (androidx.compose.ui.graphics.Color) -> Unit) {
            val colour = if (here == route) Tint.text else Tint.quiet.copy(alpha = 0.75f)
            Column(
                Modifier.weight(1f)
                    .fillMaxSize()
                    .clickable(null, null, role = Role.Tab) { navigator.root(route) }
                    .semantics { selected = here == route },
                Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
                Alignment.CenterHorizontally,
            ) {
                icon(colour)
                Text(text, style = Type.small.copy(fontSize = Type.small.fontSize * 0.86f), color = colour, lines = 1)
            }
        }
        for (place in places) Tab(place.route, t(place.text)) { Icon(place.icon, size = 22.dp, color = it) }
        Tab(Route.Settings, profile.name) { Avatar(profile.name, profile.colour, 22.dp) }
    }
}
