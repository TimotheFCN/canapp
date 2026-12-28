package app.canapp.player

import android.content.pm.ActivityInfo
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.canapp.R
import app.canapp.app.LocalNavigator
import app.canapp.data.LocalWords
import app.canapp.ui.Button
import app.canapp.ui.Icon
import app.canapp.ui.LocalShape
import app.canapp.ui.Pressable
import app.canapp.ui.RoundButton
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay

/**
 * Held upright, the buttons are under the picture and always there, and under them what else there is to watch. On its
 * side, they are over it and leave.
 */
@Composable
fun Phone(theatre: Theatre, around: Around, screen: @Composable (Modifier) -> Unit) {
    val playback = theatre.playback
    val full = rememberFullScreen()
    var awake by remember { mutableStateOf(true) }
    var panel by remember { mutableStateOf<Panel?>(null) }
    var touched by remember { mutableIntStateOf(0) }
    LaunchedEffect(awake, touched, playback.paused, playback.begun, panel) {
        if (playback.paused || !playback.begun || panel != null) return@LaunchedEffect
        delay(STAYS)
        awake = false
    }
    BoxWithConstraints(
        Modifier.fillMaxSize().pointerInput(Unit) {
            // Whoever touches anything is still there.
            awaitEachGesture {
                awaitPointerEvent(PointerEventPass.Initial)
                touched++
            }
        },
    ) {
        val tall = maxHeight > maxWidth
        Immersive(!tall)
        BackHandler(!tall && full.asked) { full.change(false) }
        val touch =
            Modifier.pointerInput(playback) {
                detectTapGestures(
                    onDoubleTap = { playback.jump(if (it.x < size.width / 2) -10 else 10) },
                    onTap = { awake = !awake },
                )
            }
        val trouble = playback.trouble
        val aim = remember(playback) { Aim(playback) }
        Column(if (tall) Modifier.statusBarsPadding() else Modifier) {
            if (tall) Head(theatre, around, full)
            Box(if (tall) Modifier.fillMaxWidth().aspectRatio(16 / 9f) else Modifier.fillMaxSize()) {
                screen(Modifier.fillMaxSize().then(touch))
                if (trouble == null) Waiting(theatre)
                val shown = !tall && (awake || playback.paused) && trouble == null
                // By its whole name: the one of a column would be another.
                androidx.compose.animation.AnimatedVisibility(
                    shown,
                    enter = fadeIn(tween(140)),
                    exit = fadeOut(tween(260)),
                ) {
                    Overlay(playback, around, aim, theatre, full) { panel = it }
                }
                ReadSubtitles(theatre, raised = shown, Modifier.align(Alignment.BottomCenter))
                if (trouble != null) Sorry(playback, trouble, small = tall)
                if (!tall && trouble != null) Leave(Modifier.padding(6.dp))
            }
            if (!tall) return@Column
            Controls(theatre, around, aim) { panel = it }
            Box(Modifier.weight(1f).widthIn(max = WIDEST).align(Alignment.CenterHorizontally)) {
                Below(theatre, around)
            }
        }
    }
    Panels(theatre, panel) { panel = null }
}

private val STAYS = 4.seconds
/** Of what is under the picture, on a tablet. */
private val WIDEST = 700.dp

/** Over the picture and not on it: the way back, and what is watched. */
@Composable
private fun Head(theatre: Theatre, around: Around, full: FullScreen) =
    Row(
        Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Leave(full = full)
        val more = around.more.takeIf { theatre.passing == null }
        Column(Modifier.weight(1f).padding(horizontal = 6.dp)) {
            Text(theatre.passing?.title?.name ?: around.name, style = Type.button, lines = if (more == null) 2 else 1)
            if (more != null) Text(more, style = Type.small, color = Tint.quiet, lines = 1)
        }
        if (full.possible)
            RoundButton(R.drawable.ic_maximize, LocalWords.current(R.string.fullscreen), { full.change(true) })
    }

/** Under the picture, on as few lines as possible. */
@Composable
private fun ColumnScope.Controls(theatre: Theatre, around: Around, aim: Aim, open: (Panel) -> Unit) {
    val playback = theatre.playback
    val usable = playback.trouble == null
    // From a channel that does not come, one goes to another.
    if (!usable && !playback.channel) return Spacer(Modifier.height(12.dp))
    Column(
        Modifier.widthIn(max = WIDEST)
            .align(Alignment.CenterHorizontally)
            .padding(LocalShape.current.edge, 6.dp, LocalShape.current.edge, 12.dp),
    ) {
        if (playback.channel) Moment(playback, around, aim, theatre)
        if (!usable) return@Column
        if (playback.channel) TouchLine(playback, around, aim)
        else
            Row(Modifier, Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                val length = playback.playing?.duration ?: 0
                val style = Type.name.copy(fontFeatureSettings = "tnum")
                Text(clock(aim.moment), style = style)
                Box(Modifier.weight(1f)) { TouchLine(playback, around, aim) }
                Text(clock(length.toDouble()), style = style)
            }
        Box(Modifier.fillMaxWidth(), Alignment.Center) {
            Quality(playback, Modifier.align(Alignment.CenterStart).offset(x = (-14).dp), open)
            Moves(playback, null, Modifier)
            Sound(playback, Modifier.align(Alignment.CenterEnd).offset(x = 12.dp), open)
        }
        val length = playback.playing?.duration
        if (!playback.channel && length != null && length - playback.time < NEAR_END)
            around.following?.let {
                val next = LocalWords.current(R.string.next_episode)
                Button(
                    next,
                    it,
                    Modifier.padding(top = 12.dp).align(Alignment.CenterHorizontally),
                    R.drawable.ic_skip_forward,
                    main = true,
                )
            }
    }
}

@Composable
private fun Quality(playback: Playback, modifier: Modifier = Modifier, open: (Panel) -> Unit) {
    val playing = playback.playing ?: return
    if (playing.qualities.size < 2 && !playback.hasOther(playing)) return
    val t = LocalWords.current
    val name = t.quality(playing.quality)
    val label = "${t(R.string.quality)}: $name"
    Pressable(
        { open(Panel.Quality) },
        modifier.semantics { contentDescription = label },
        rest = Color.Transparent,
        padding = PaddingValues(14.dp, 10.dp),
    ) {
        Text(name, style = Type.button, color = it.text, lines = 1)
    }
}

@Composable
private fun Sound(playback: Playback, modifier: Modifier = Modifier, open: (Panel) -> Unit) {
    val playing = playback.playing?.takeIf { it.hasTracks } ?: return
    RoundButton(R.drawable.ic_captions, LocalWords.current(playing.tracksName()), { open(Panel.Sound) }, modifier)
}

/** Everything over the picture. */
@Composable
private fun Overlay(
    playback: Playback,
    around: Around,
    aim: Aim,
    theatre: Theatre,
    full: FullScreen,
    open: (Panel) -> Unit,
) {
    val t = LocalWords.current
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.55f))) {
        // In the middle of the screen, wherever the camera is.
        if (!playback.waiting) Moves(playback, around, Modifier.align(Alignment.Center))
        Column(
            Modifier.fillMaxSize()
                .windowInsetsPadding(WindowInsets.displayCutout)
                .padding(horizontal = 18.dp, vertical = 8.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Leave(full = full)
                Column(Modifier.weight(1f).padding(horizontal = 8.dp)) {
                    Text(theatre.passing?.title?.name ?: around.name, style = Type.heading, lines = 1)
                    if (theatre.passing == null)
                        around.more?.let { Text(it, style = Type.small, color = Tint.quiet, lines = 1) }
                }
                if (playback.channel && playback.wanted.title.guide != null)
                    RoundButton(R.drawable.ic_calendar_days, t(R.string.guide), { open(Panel.Guide) })
                Quality(playback, open = open)
                Sound(playback, open = open)
                if (full.possible)
                    RoundButton(R.drawable.ic_minimize, t(R.string.leave_fullscreen), { full.change(false) })
            }
            Spacer(Modifier.weight(1f))
            Moment(playback, around, aim, theatre)
            TouchLine(playback, around, aim)
        }
    }
}

@Composable
private fun Leave(modifier: Modifier = Modifier, full: FullScreen? = null) {
    val navigator = LocalNavigator.current
    val leave = { if (full?.asked == true) full.change(false) else navigator.back() }
    val behind = if (full == null) Color.Black.copy(alpha = 0.45f) else Color.Transparent
    RoundButton(R.drawable.ic_arrow_left, LocalWords.current(R.string.back), leave, modifier, rest = behind)
}

@Composable
private fun TouchLine(playback: Playback, around: Around, aim: Aim) =
    if (playback.channel) BroadcastLine(aim, playback, (around as? Days)?.programmes.orEmpty(), lively = true)
    else FilmLine(aim, playback.playing?.duration ?: 0, lively = true, playback::seek)

/** The time, and on its right the way to live, to another channel or to the next episode. */
@Composable
private fun Moment(playback: Playback, around: Around, aim: Aim, theatre: Theatre) {
    val t = LocalWords.current
    everySecond()
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        val time = aim.moment
        val length = playback.playing?.duration
        if (!playback.channel) {
            Text(clock(time), style = Type.name.copy(fontFeatureSettings = "tnum"))
            if (length != null) Text(clock(length.toDouble()), Modifier.weight(1f), Type.clock, Tint.quiet)
            if (length != null && length - time < NEAR_END)
                around.following?.let {
                    Button(t(R.string.next_episode), it, icon = R.drawable.ic_skip_forward, main = true)
                }
            return@Row
        }
        // What does not come does not get late.
        val live = if (playback.trouble != null) playback.live else playback.isLive(time)
        Text(t.moment(time), style = Type.name.copy(fontFeatureSettings = "tnum"))
        val more =
            if (playback.missed) t(R.string.no_replay)
            else if (live) t(R.string.is_live) else late(playback.now() - time)
        Text(more, Modifier.weight(1f), Type.clock, Tint.quiet, lines = 1)
        if (!live) Button(t(R.string.to_live), playback::toLive, icon = R.drawable.ic_circle_play)
        else {
            RoundButton(R.drawable.ic_chevron_down, t(R.string.previous_channel), { theatre.zap(-1) }, rest = Tint.fill)
            val up = Modifier.rotate(180f)
            RoundButton(R.drawable.ic_chevron_down, t(R.string.next_channel), { theatre.zap(1) }, up, rest = Tint.fill)
        }
    }
}

/** Back, on, and to what is [around], unless there is a list of it. */
@Composable
private fun Moves(playback: Playback, around: Around?, modifier: Modifier) {
    val t = LocalWords.current
    val beside = around != null && (playback.channel || around.following != null)
    Row(modifier, Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
        if (beside) {
            val again = around.restart ?: { playback.seek(0.0) }.takeIf { !playback.channel }
            RoundButton(R.drawable.ic_skip_back, t(R.string.from_start), again ?: {}, enabled = again != null)
        }
        Jump(R.drawable.ic_rotate_ccw, t(R.string.back_ten)) { playback.jump(-10) }
        val (name, icon) =
            if (playback.paused) R.string.play to R.drawable.ic_play else R.string.pause to R.drawable.ic_pause
        if (around != null) RoundButton(icon, t(name), playback::toggle, size = 44.dp)
        else
            Pressable(
                playback::toggle,
                Modifier.semantics { contentDescription = t(name) },
                rest = Color.White,
                shape = CircleShape,
                padding = PaddingValues(18.dp),
            ) {
                Icon(icon, size = 28.dp, color = Tint.ink)
            }
        val on = !playback.isLive(playback.time)
        Jump(R.drawable.ic_rotate_cw, t(R.string.forward_ten), on) { playback.jump(10) }
        if (beside) {
            val name = if (playback.channel) R.string.next_programme else R.string.next_episode
            val on = around.following
            RoundButton(R.drawable.ic_skip_forward, t(name), on ?: {}, enabled = on != null)
        }
    }
}

@Composable
private fun Jump(icon: Int, label: String, enabled: Boolean = true, onClick: () -> Unit) =
    Pressable(
        onClick,
        Modifier.semantics { contentDescription = label },
        rest = Color.Transparent,
        enabled = enabled,
        shape = CircleShape,
        padding = PaddingValues(10.dp),
    ) { surface ->
        Box(Modifier.size(34.dp), Alignment.Center) {
            Icon(icon, size = 34.dp, color = surface.text)
            Text("10", Modifier.padding(top = 2.dp), Type.button.copy(fontSize = 10.sp, lineHeight = 10.sp))
        }
    }

/** The picture on the whole of a phone, which is then held sideways. */
private class FullScreen(val possible: Boolean, private val turn: (Int) -> Unit) {
    /** By its button, and not because the phone was turned. */
    var asked by mutableStateOf(false)
        private set

    fun change(on: Boolean) {
        turn(
            when {
                on -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                asked -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
                else -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
            },
        )
        asked = on
    }
}

@Composable
private fun rememberFullScreen(): FullScreen {
    val activity = LocalActivity.current
    // Tablets stay as they are held.
    val phone = LocalConfiguration.current.smallestScreenWidthDp < 600
    DisposableEffect(activity) {
        onDispose { activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED }
    }
    return remember(activity, phone) { FullScreen(phone) { activity?.requestedOrientation = it } }
}

/** Without the bars of the system, which a swipe brings back. */
@Composable
private fun Immersive(on: Boolean) {
    val window = LocalActivity.current?.window ?: return
    DisposableEffect(window, on) {
        val bars = WindowCompat.getInsetsController(window, window.decorView)
        bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        if (on) bars.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { bars.show(WindowInsetsCompat.Type.systemBars()) }
    }
}
