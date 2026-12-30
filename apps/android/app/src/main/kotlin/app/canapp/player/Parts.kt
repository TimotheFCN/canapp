package app.canapp.player

import android.icu.text.ListFormatter
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Programme
import app.canapp.api.Refusal
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.data.Clock
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.When
import app.canapp.data.at
import app.canapp.data.kept
import app.canapp.data.watch
import app.canapp.pages.Instead
import app.canapp.pages.Programmes
import app.canapp.ui.Button
import app.canapp.ui.ChannelLogo
import app.canapp.ui.LocalShape
import app.canapp.ui.Message
import app.canapp.ui.Picture
import app.canapp.ui.Settle
import app.canapp.ui.Sheet
import app.canapp.ui.Width
import app.canapp.ui.sized
import java.util.Locale
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay

private fun two(n: Int) = n.toString().padStart(2, '0')

/** Of a film: "1:02:03". */
fun clock(seconds: Double): String {
    val s = seconds.toInt().coerceAtLeast(0)
    return if (s < 3600) "${s / 60}:${two(s % 60)}" else "${s / 3600}:${two(s / 60 % 60)}:${two(s % 60)}"
}

/** Of a channel, behind live: "−34:12". Days are said by the date. */
fun late(seconds: Double) = "−${clock(seconds)}"

/** The next episode is offered this many seconds before the end. */
const val NEAR_END = 40

/** Goes by, for what changes with the time also while nothing plays. */
@Composable
fun everySecond(): Int {
    var seconds by remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(1.seconds)
            seconds++
        }
    }
    return seconds
}

/** Until there is a first picture, that of the title. Then only a ring, when nothing comes. */
@Composable
fun Waiting(theatre: Theatre) {
    val playback = theatre.playback
    val profile = LocalSession.current.profile.id
    val passing = theatre.passing
    val title = passing?.title ?: playback.wanted.title
    val cover = passing != null || !playback.begun
    if (cover)
        Box(Modifier.fillMaxSize().background(Color.Black), Alignment.Center) {
            if (!playback.channel) {
                val backdrop = watch(Queries.title(profile, title.id)).value?.details?.backdrop
                if (backdrop != null)
                    Picture(sized(backdrop, Width.Large), Modifier.fillMaxSize().graphicsLayer { alpha = 0.4f })
            }
        }
    if (!cover && !playback.waiting) return
    Box(Modifier.fillMaxSize(), Alignment.Center) {
        Column(Modifier, Arrangement.spacedBy(28.dp), Alignment.CenterHorizontally) {
            if (cover && playback.channel) ChannelLogo(title, profile, Modifier.size(180.dp, 108.dp))
            Box(Modifier.size(44.dp)) { Ring() }
        }
    }
}

@Composable
private fun Ring() {
    val label = LocalWords.current(R.string.loading)
    // What takes only a moment is not said.
    var there by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(350.milliseconds)
        there = true
    }
    if (!there) return
    val turn by
        rememberInfiniteTransition().animateFloat(0f, 360f, infiniteRepeatable(tween(900, easing = LinearEasing)))
    Canvas(Modifier.fillMaxSize().semantics { contentDescription = label }.graphicsLayer { rotationZ = turn }) {
        val stroke = Stroke(4.dp.toPx(), cap = StrokeCap.Round)
        drawCircle(Color.White, style = stroke, alpha = 0.2f)
        drawArc(Color.White, 0f, 90f, useCenter = false, style = stroke)
    }
}

/**
 * Why nothing plays, and what can be done. [modifier]: of its button, where a remote begins. [small]: in a low picture.
 */
@Composable
fun Sorry(playback: Playback, trouble: Trouble, modifier: Modifier = Modifier, small: Boolean = false) {
    val t = LocalWords.current
    val navigator = LocalNavigator.current
    val why = trouble.why
    val (title, hint) =
        when (why) {
            is Refusal.Busy -> {
                val people = ListFormatter.getInstance(Locale.forLanguageTag(t.language)).format(why.watching)
                // Nobody of this account: who else is watching stays unsaid.
                if (why.watching.isEmpty()) t(R.string.all_busy) to t(R.string.unreachable_hint)
                else t(R.string.busy) to t(R.string.busy_by, people)
            }
            Refusal.Unreachable -> t(R.string.unreachable) to t(R.string.unreachable_hint)
            Refusal.Unsupported -> t(R.string.unsupported) to t(R.string.unsupported_hint)
            Refusal.NotPlayable -> t(R.string.not_playable) to t(R.string.not_playable_hint)
            Refusal.NoReplay -> t(R.string.no_replay) to null
            Refusal.Replaced,
            null -> t(R.string.wrong) to t(R.string.wrong_hint)
        }
    val icon = if (why is Refusal.Busy) R.drawable.ic_monitor_play else R.drawable.ic_triangle_alert
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.8f))) {
        Message(title, hint = hint, icon = icon.takeIf { !small }) {
            val past = playback.channel && !playback.live
            if (past) Button(t(R.string.to_live), playback::toLive, modifier, main = true)
            if (why == Refusal.NotPlayable) Button(t(R.string.back), navigator::back, modifier, main = true)
            else Button(t(R.string.retry), playback::retry, if (past) Modifier else modifier, main = !past)
        }
    }
}

/** What is read in the picture. [raised]: over what lies at the bottom. */
@Composable
fun ReadSubtitles(theatre: Theatre, raised: Boolean, modifier: Modifier) {
    val playback = theatre.playback
    val playing = playback.playing ?: return
    val index = playing.subtitlesFor(theatre.wish)
    if (index == null || playback.trouble != null) return
    val tv = LocalShape.current.tv
    val bottom by
        animateDpAsState(
            if (tv) if (raised) 196.dp else 30.dp else if (raised) 104.dp else 10.dp,
            tween(300, easing = Settle),
        )
    Subtitles(
        playback,
        playing.address.replace("index.m3u8", "subtitles-$index.vtt"),
        modifier.padding(horizontal = if (tv) 96.dp else 24.dp).padding(bottom = bottom),
    )
}

/** What opens beside or under the picture. */
enum class Panel {
    Guide,
    Quality,
    Sound,
}

@Composable
fun Panels(theatre: Theatre, panel: Panel?, close: () -> Unit) {
    val playback = theatre.playback
    if (panel == Panel.Guide) return GuidePanel(playback, close)
    val playing = playback.playing ?: return
    when (panel) {
        Panel.Quality -> QualityMenu(playback, playing, close)
        Panel.Sound -> SoundMenu(playback, playing, theatre.wish, { theatre.wish = it }, close)
        else -> Unit
    }
}

/** The days of the channel, at what is watched. */
@Composable
private fun GuidePanel(playback: Playback, close: () -> Unit) =
    Sheet(LocalWords.current(R.string.guide), close) { leave ->
        PlayedProgrammes(playback, remember { playback.time }, leave = leave)
    }

/** Pressed, a programme plays. With a remote, the one that is on starts again. */
@Composable
fun PlayedProgrammes(playback: Playback, at: Double, instead: Instead? = null, leave: () -> Unit = {}) {
    val again = { programme: Programme ->
        playback.seek(programme.start + 1.0)
        leave()
    }
    val touch = !LocalShape.current.tv
    Programmes(playback.wanted.title.id, at, instead, again.takeIf { touch }) { programme ->
        val now = Clock.present()
        val on = programme.at(now) == When.On
        when {
            programme.at(now) == When.Coming -> Unit
            programme.kept(playback.kept, now) && !(on && touch) -> again(programme)
            on -> {
                playback.toLive()
                leave()
            }
        }
    }
}
