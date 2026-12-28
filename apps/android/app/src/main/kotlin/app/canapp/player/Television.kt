package app.canapp.player

import android.view.KeyEvent as Keys
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Programme
import app.canapp.app.LocalSession
import app.canapp.data.LocalWords
import app.canapp.ui.Button
import app.canapp.ui.ChannelLogo
import app.canapp.ui.LocalShape
import app.canapp.ui.OnAir
import app.canapp.ui.RoundButton
import app.canapp.ui.Settle
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay

/** What lies over the picture. */
private enum class Over {
    Nothing,
    /** What is on, and where one is in it. The keys still move in the picture. */
    Info,
    /** The buttons too, and the keys move among them. */
    Buttons,
}

/** How long it stays after the last key. */
private val STAYS = 4.seconds

/** With a remote: the picture takes all of the screen, and the keys do most things without any button. */
@Composable
fun Television(theatre: Theatre, around: Around, screen: @Composable (Modifier) -> Unit) {
    val playback = theatre.playback
    var over by remember { mutableStateOf(Over.Info) }
    var panel by remember { mutableStateOf<Panel?>(null) }
    var touched by remember { mutableIntStateOf(0) }
    var onLine by remember { mutableStateOf(false) }
    val picture = remember { FocusRequester() }
    val button = remember { FocusRequester() }
    val offer = remember { FocusRequester() }

    LaunchedEffect(playback) { over = Over.Info }
    // Whoever stops it, a picture that stands still says why.
    LaunchedEffect(playback.paused) { if (playback.paused && over == Over.Nothing) over = Over.Info }
    LaunchedEffect(over, touched, playback.paused, playback.begun, panel) {
        if (playback.paused || !playback.begun || panel != null) return@LaunchedEffect
        delay(STAYS)
        over = Over.Nothing
    }
    val nearEnd by
        remember(playback) {
            derivedStateOf {
                val length = playback.playing?.duration
                length != null && playback.begun && length - playback.time < NEAR_END
            }
        }
    val offered = nearEnd && !playback.channel && around.following != null && over != Over.Buttons
    val trouble = playback.trouble
    LaunchedEffect(over == Over.Buttons, offered, trouble) {
        when {
            trouble != null -> button
            over == Over.Buttons -> button
            offered -> offer
            else -> picture
        }.requestFocus()
    }
    BackHandler(over == Over.Buttons && trouble == null) { over = Over.Nothing }

    fun jump(way: Int, held: Int) {
        // Held keys are repeated twenty times a second.
        if (held % 3 != 0) return
        val by = if (held < 20) 10 else if (held < 60) 30 else 60
        if (over == Over.Nothing) over = Over.Info
        playback.jump(way * by, more = held > 0)
    }

    fun zap(way: Int) {
        over = Over.Info
        theatre.zap(way)
    }

    /** Whether a key was for the picture, and not for what lies over it. */
    fun press(key: Int, held: Int): Boolean {
        when (key) {
            Keys.KEYCODE_MEDIA_PLAY_PAUSE -> {
                if (held == 0) playback.toggle()
                over = Over.Buttons
            }
            Keys.KEYCODE_MEDIA_PLAY -> if (playback.paused) playback.toggle()
            Keys.KEYCODE_MEDIA_PAUSE -> if (!playback.paused) playback.toggle()
            Keys.KEYCODE_MEDIA_REWIND -> jump(-1, held)
            Keys.KEYCODE_MEDIA_FAST_FORWARD -> jump(1, held)
            Keys.KEYCODE_CHANNEL_UP -> zap(1)
            Keys.KEYCODE_CHANNEL_DOWN -> zap(-1)
            Keys.KEYCODE_GUIDE -> if (playback.channel) panel = Panel.Guide
            Keys.KEYCODE_CAPTIONS,
            Keys.KEYCODE_MEDIA_AUDIO_TRACK -> if (playback.playing?.hasTracks == true) panel = Panel.Sound
            Keys.KEYCODE_INFO -> over = if (over == Over.Nothing) Over.Info else Over.Nothing
            else -> {
                val away = over != Over.Buttons
                val up = key == Keys.KEYCODE_DPAD_UP
                if (playback.channel && (up || key == Keys.KEYCODE_DPAD_DOWN) && (away || trouble != null))
                    zap(if (up) 1 else -1)
                else if (trouble != null) return false
                else if (key == Keys.KEYCODE_DPAD_LEFT && (away || onLine)) jump(-1, held)
                else if (key == Keys.KEYCODE_DPAD_RIGHT && (away || onLine)) jump(1, held)
                else if (key == Keys.KEYCODE_DPAD_UP || key == Keys.KEYCODE_DPAD_DOWN)
                    if (away) over = Over.Buttons else return false
                else return false
            }
        }
        return true
    }

    /** Pressed on the picture, as opposed to a button. It counts once it is over: a button may be there by then. */
    fun choose() {
        // A film stops. Of a channel, one more often wants to know what it is.
        if (!playback.channel || playback.paused) playback.toggle()
        over = Over.Buttons
    }

    fun onKey(event: KeyEvent): Boolean {
        val key = event.nativeKeyEvent.keyCode
        val down = event.type == KeyEventType.KeyDown
        if (down) touched++
        if (key == Keys.KEYCODE_DPAD_CENTER || key == Keys.KEYCODE_ENTER) {
            if (trouble != null || offered || (over == Over.Buttons && !onLine)) return false
            if (!down) if (onLine) playback.toggle() else choose()
            return true
        }
        return down && press(key, event.nativeKeyEvent.repeatCount)
    }

    Box(
        Modifier.fillMaxSize().background(Color.Black).onPreviewKeyEvent(::onKey).focusRequester(picture).focusable(),
    ) {
        screen(Modifier.fillMaxSize())
        val shown = over != Over.Nothing && trouble == null
        if (trouble == null) Waiting(theatre)
        AnimatedVisibility(
            shown,
            Modifier.align(Alignment.BottomCenter),
            enter = fadeIn(tween(140)),
            exit = fadeOut(tween(260)),
        ) {
            Column(
                Modifier.fillMaxWidth()
                    .background(SHADE)
                    .padding(LocalShape.current.edge, 90.dp, LocalShape.current.edge, 34.dp),
            ) {
                val passing = theatre.passing
                if (passing != null) Passing(theatre, passing.now)
                else {
                    Heading(theatre, around)
                    Where(playback, around, lively = onLine || over == Over.Info) { onLine = it }
                    AnimatedVisibility(
                        over == Over.Buttons,
                        enter = expandVertically(tween(200, easing = Settle)) + fadeIn(tween(200)),
                        exit = shrinkVertically(tween(160)) + fadeOut(tween(100)),
                    ) {
                        Buttons(playback, around, button) { panel = it }
                    }
                }
            }
        }
        ReadSubtitles(theatre, raised = shown, Modifier.align(Alignment.BottomCenter))
        if (offered) {
            val above = if (shown) 150.dp else LocalShape.current.edge
            Button(
                LocalWords.current(R.string.next_episode),
                { around.following?.invoke() },
                Modifier.align(Alignment.BottomEnd)
                    .padding(end = LocalShape.current.edge, bottom = above)
                    .focusRequester(offer),
                R.drawable.ic_skip_forward,
                main = true,
            )
        }
        if (trouble != null) Sorry(playback, trouble, Modifier.focusRequester(button))
    }
    Panels(theatre, panel) { panel = null }
}

/** So that words can be read on any picture. */
private val SHADE = Brush.verticalGradient(0f to Color.Transparent, 0.5f to Color(0xB3000000), 1f to Color(0xE6000000))

@Composable
private fun Heading(theatre: Theatre, around: Around) {
    val playback = theatre.playback
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (playback.channel) {
            val profile = LocalSession.current.profile.id
            ChannelLogo(playback.wanted.title, profile, Modifier.size(84.dp, 50.dp), small = true)
            Spacer(Modifier.width(18.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(around.name, style = Type.page, lines = 1)
            around.more?.let { Text(it, style = Type.body, color = Tint.quiet, lines = 1) }
        }
        if (playback.missed) Text(LocalWords.current(R.string.no_replay), style = Type.name)
    }
}

/** A channel on the way to another. */
@Composable
private fun Passing(theatre: Theatre, now: Programme?) {
    val channel = theatre.passing ?: return
    Row(verticalAlignment = Alignment.CenterVertically) {
        ChannelLogo(channel.title, LocalSession.current.profile.id, Modifier.size(84.dp, 50.dp), small = true)
        Spacer(Modifier.width(18.dp))
        Column(Modifier.weight(1f)) {
            Text(now?.title ?: channel.title.name, style = Type.page, lines = 1)
            if (now != null) Text(channel.title.name, style = Type.body, color = Tint.quiet, lines = 1)
        }
    }
    Box(Modifier.fillMaxWidth().height(62.dp).padding(top = 22.dp)) { if (now != null) OnAir(now) }
}

/** The line, and the times at its ends. */
@Composable
private fun Where(playback: Playback, around: Around, lively: Boolean, onLine: (Boolean) -> Unit) {
    val t = LocalWords.current
    val aim = remember(playback) { Aim(playback) }
    val line = Modifier.padding(top = 12.dp).onFocusChanged { onLine(it.isFocused) }.focusable()
    everySecond()
    val length = playback.playing?.duration ?: 0
    if (playback.channel) BroadcastLine(aim, playback, (around as? Days)?.programmes.orEmpty(), lively, line)
    else FilmLine(aim, length, lively, playback::seek, line)
    Row(Modifier.fillMaxWidth().height(22.dp), Arrangement.spacedBy(12.dp)) {
        if (playback.channel) {
            Text(t.moment(playback.time), style = Type.clock)
            val live = playback.isLive(playback.time)
            Text(
                if (live) t(R.string.is_live) else late(playback.now() - playback.time),
                Modifier.weight(1f),
                Type.clock,
                Tint.quiet,
            )
            (around as? Days)?.programme?.let {
                Text("${t.time(it.start)} – ${t.time(it.stop)}", style = Type.clock, color = Tint.quiet)
            }
        } else {
            Text(clock(playback.time), Modifier.weight(1f), Type.clock)
            if (length > 0) Text(clock(length.toDouble()), style = Type.clock, color = Tint.quiet)
        }
    }
}

@Composable
private fun Buttons(playback: Playback, around: Around, first: FocusRequester, open: (Panel) -> Unit) {
    val t = LocalWords.current
    val playing = playback.playing
    Row(Modifier.fillMaxWidth().padding(top = 14.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
        val (name, icon) =
            if (playback.paused) R.string.play to R.drawable.ic_play else R.string.pause to R.drawable.ic_pause
        RoundButton(icon, t(name), playback::toggle, Modifier.focusRequester(first), rest = Tint.fillMore)
        around.restart?.let { Button(t(R.string.from_start), it, icon = R.drawable.ic_skip_back) }
        around.following?.let {
            if (playback.channel)
                RoundButton(R.drawable.ic_skip_forward, t(R.string.next_programme), it, rest = Tint.fillMore)
            else Button(t(R.string.next_episode), it, icon = R.drawable.ic_skip_forward)
        }
        if (playback.channel && !playback.isLive(playback.time))
            Button(t(R.string.to_live), playback::toLive, icon = R.drawable.ic_circle_play)
        Spacer(Modifier.weight(1f))
        if (playback.channel && playback.wanted.title.guide != null)
            Button(t(R.string.guide), { open(Panel.Guide) }, icon = R.drawable.ic_calendar_days)
        if (playing == null) return@Row
        if (playing.qualities.size > 1 || playback.hasOther(playing))
            Button(t.quality(playing.quality), { open(Panel.Quality) })
        if (playing.hasTracks)
            // With all that a channel can have, there is only room for a short word.
            Button(
                t(if (playback.channel) R.string.sound else playing.tracksName()),
                { open(Panel.Sound) },
                icon = R.drawable.ic_captions,
            )
    }
}
