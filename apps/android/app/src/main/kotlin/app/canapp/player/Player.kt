package app.canapp.player

import android.view.SurfaceView
import androidx.annotation.OptIn
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.LifecycleStartEffect
import androidx.media3.common.Player.Listener
import androidx.media3.common.VideoSize
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import app.canapp.api.Channel
import app.canapp.api.json
import app.canapp.app.LocalCanapp
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Width
import app.canapp.ui.sized
import kotlin.time.Duration.Companion.milliseconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** One title after the other, in the same picture. */
class Theatre(
    private val player: ExoPlayer,
    private val scope: CoroutineScope,
    first: Route.Watch,
    private val play: (Route.Watch) -> Playback,
) {
    var playback by mutableStateOf(play(first))
        private set

    /** Those of the country of this one. */
    var channels by mutableStateOf(emptyList<Channel>())
    /** Already named, while the keys that change channel are still being pressed. */
    var passing by mutableStateOf<Channel?>(null)
        private set

    /** What a person wants to read. */
    var wish by mutableStateOf<Wish>(Wish.Suggested)
    /** Width of the picture for a height of one. */
    var ratio by mutableFloatStateOf(16 / 9f)
        private set

    private var stays: Job? = null

    init {
        player.addListener(
            object : Listener {
                override fun onVideoSizeChanged(size: VideoSize) {
                    if (size.height > 0) ratio = size.width * size.pixelWidthHeightRatio / size.height
                }
            },
        )
    }

    fun change(route: Route.Watch) {
        stays?.cancel()
        passing = null
        playback.close()
        playback = play(route)
    }

    /** Those one goes through from this one: about the same thing. */
    fun beside(id: String): List<Channel> {
        val topic = channels.find { it.title.id == id }?.topic
        return channels.filter { it.topic == topic }
    }

    /** The channel after this one, or before. Who passes by does not ask for its stream. */
    fun zap(by: Int) {
        val here = passing?.title?.id ?: playback.wanted.title.id
        val same = beside(here)
        val index = same.indexOfFirst { it.title.id == here }
        if (index < 0 || same.size < 2) return
        val next = same[(index + by).mod(same.size)]
        passing = next
        stays?.cancel()
        stays = scope.launch {
            delay(STAYS)
            change(Route.Watch(next.title))
        }
    }

    fun close() {
        stays?.cancel()
        playback.close()
        player.release()
    }

    private companion object {
        val STAYS = 350.milliseconds
    }
}

private val WatchSaver = Saver<Route.Watch, String>({ json.encodeToString(it) }, { json.decodeFromString(it) })

/** Plays a title until someone leaves. */
@OptIn(UnstableApi::class)
@Composable
fun Player(route: Route.Watch) {
    val context = LocalContext.current
    val canapp = LocalCanapp.current
    val session = LocalSession.current
    val navigator = LocalNavigator.current
    val shape = LocalShape.current
    var wanted by rememberSaveable(stateSaver = WatchSaver) { mutableStateOf(route) }
    val player = remember { newPlayer(context, canapp.http) }
    val theatre = remember {
        val device = Device(context, canapp.tv)
        val scope = canapp.connection!!.scope
        Theatre(player, scope, wanted) { Playback(player, session, canapp.http, device, canapp.habits, scope, it) }
    }
    DisposableEffect(theatre) { onDispose(theatre::close) }
    // In the background, a stream would be kept from the others.
    LifecycleStartEffect(theatre) {
        theatre.playback.back()
        onStopOrDispose { theatre.playback.leave() }
    }
    theatre.channels = channelsBeside(theatre.playback.wanted)
    val playback = theatre.playback
    LaunchedEffect(playback) { wanted = playback.wanted }

    val around = rememberAround(theatre)
    LaunchedEffect(playback.ended) { if (playback.ended) around.following?.invoke() ?: navigator.back() }
    val image = playback.wanted.title.image
    MediaKeys(
        playback,
        around.name,
        around.more,
        if (playback.channel) image?.let { LocalServer.current.logo(playback.wanted.title.id, session.profile.id) }
        else sized(image, Width.Middle),
    ) {
        if (playback.channel) theatre.zap(it) else if (it > 0) around.following?.invoke() else playback.seek(0.0)
    }
    val screen: @Composable (Modifier) -> Unit = { Screen(theatre, player, it) }
    if (shape.tv) Television(theatre, around, screen) else Phone(theatre, around, screen)
}

@Composable
private fun Screen(theatre: Theatre, player: ExoPlayer, modifier: Modifier) {
    val paused = theatre.playback.paused
    Box(modifier.background(Color.Black), Alignment.Center) {
        AndroidView(
            { context ->
                SurfaceView(context).also {
                    player.setVideoSurfaceView(it)
                    followFrameRate(context, player, it)
                }
            },
            Modifier.aspectRatio(theatre.ratio),
            onRelease = player::clearVideoSurfaceView,
        ) {
            it.keepScreenOn = !paused
        }
    }
}
