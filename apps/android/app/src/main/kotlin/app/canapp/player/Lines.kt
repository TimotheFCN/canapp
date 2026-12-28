package app.canapp.player

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Programme
import app.canapp.data.LocalWords
import app.canapp.ui.LocalShape
import app.canapp.ui.Settle
import app.canapp.ui.Tint
import kotlin.math.abs

/** Where one is, and where a finger wants to go meanwhile. */
class Aim(private val playback: Playback) {
    var held by mutableStateOf<Double?>(null)

    val moment
        get() = held ?: playback.time
}

private fun Color.at(share: Float) = copy(alpha = share)

/** What a finger does on a line: [follow] it, then [release]. */
private fun Modifier.slide(follow: (Float) -> Unit, release: (Boolean) -> Unit) =
    pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown()
            down.consume()
            follow(down.position.x)
            release(
                drag(down.id) {
                    it.consume()
                    follow(it.position.x)
                },
            )
        }
    }

private fun DrawScope.handle(x: Float, near: Float) =
    drawCircle(Color.White, (7 + 3 * near).dp.toPx(), Offset(x, center.y))

private fun DrawScope.thick(near: Float) = (4 + 3 * near).dp.toPx()

/** [lively]: a remote is on it. */
@Composable
private fun near(lively: Boolean) =
    animateFloatAsState(if (lively || !LocalShape.current.tv) 1f else 0f, tween(160, easing = Settle))

/** From the beginning of a film to its end. */
@Composable
fun FilmLine(aim: Aim, duration: Int, lively: Boolean, seek: (Double) -> Unit, modifier: Modifier = Modifier) {
    val near by near(lively)
    val label = LocalWords.current(R.string.position)
    var width by remember { mutableFloatStateOf(1f) }
    val length by rememberUpdatedState(duration)
    val touch =
        Modifier.slide({ aim.held = (it / width).coerceIn(0f, 1f).toDouble() * length }) { done ->
            val to = aim.held
            if (done && to != null) seek(to)
            aim.held = null
        }
    Canvas(
        modifier
            .fillMaxWidth()
            .height(if (LocalShape.current.tv) 28.dp else 40.dp)
            .onSizeChanged { width = it.width.toFloat() }
            .then(if (LocalShape.current.tv) Modifier else touch)
            .semantics { contentDescription = label },
    ) {
        val x = if (duration > 0) (aim.moment / duration).toFloat().coerceIn(0f, 1f) * size.width else 0f
        val thick = thick(near)
        val top = center.y - thick / 2
        val round = CornerRadius(thick / 2)
        drawRoundRect(Color.White.at(0.32f), Offset(0f, top), Size(size.width, thick), round)
        drawRoundRect(Tint.lamp, Offset(0f, top), Size(x, thick), round)
        handle(x, near)
    }
}

/** Close enough to the start of a programme, or to the present, to mean it. */
private val NEAR = 10.dp
/** Where the picture stays while time goes by, as shares of the width. */
private const val LEFT = 0.12
private const val RIGHT = 0.8

/**
 * The days of a channel, side by side, always at the same scale: a small move is the same few minutes whether a
 * programme is short or long, and nothing ends where a programme does.
 */
@Composable
fun BroadcastLine(
    aim: Aim,
    playback: Playback,
    programmes: List<Programme>,
    lively: Boolean,
    modifier: Modifier = Modifier,
) {
    val near by near(lively)
    val label = LocalWords.current(R.string.position)
    val density = LocalDensity.current
    var width by remember { mutableFloatStateOf(0f) }
    // A phone shows an hour, a television almost two.
    val perPixel = (if (width / density.density < 700) 10 else 7.5).toDouble() / density.density
    val span = width * perPixel
    // The moment at the left end. It follows the picture, and glides back to it.
    val left = remember { Animatable(0f) }
    val base = remember { playback.time }
    if (width > 0)
        LaunchedEffect(width) {
            left.snapTo((playback.time - base - span * 0.7).toFloat())
            snapshotFlow { playback.time }
                .collect { time ->
                    if (aim.held != null) return@collect
                    val here = left.value + base
                    val target = here.coerceIn(time - span * RIGHT, time - span * LEFT)
                    if (abs(target - here) < 4 * perPixel) left.snapTo((target - base).toFloat())
                    else left.animateTo((target - base).toFloat(), tween(320, easing = Settle))
                }
        }
    val known by rememberUpdatedState(programmes)
    val scale by rememberUpdatedState(perPixel)
    val touch =
        Modifier.slide({ x ->
            val moment = left.value + base + x * scale
            val close = with(density) { NEAR.toPx() } * scale
            val now = playback.now()
            aim.held =
                if (moment > now - close) now
                else
                    (known.find { abs(it.start - moment) < close }?.start?.toDouble() ?: moment).coerceAtLeast(
                        playback.oldest(),
                    )
        }) { done ->
            val to = aim.held
            if (done && to != null) if (to > playback.now() - 1) playback.toLive() else playback.seek(to)
            aim.held = null
        }
    Canvas(
        modifier
            .fillMaxWidth()
            .height(if (LocalShape.current.tv) 28.dp else 40.dp)
            .onSizeChanged { width = it.width.toFloat() }
            .then(if (LocalShape.current.tv) Modifier else touch)
            .semantics { contentDescription = label },
    ) {
        if (span <= 0) return@Canvas
        val from = left.value + base
        val moment = aim.moment
        val (oldest, now) = playback.oldest() to playback.now()
        val thick = thick(near)
        val gap = 3.dp.toPx()
        fun place(at: Double) = ((at - from) / perPixel).toFloat()
        fun block(start: Double, stop: Double) {
            val end = place(stop) - gap
            fun part(a: Double, b: Double, color: Color) {
                val x = place(a.coerceAtLeast(start)).coerceAtLeast(0f)
                val to = place(b.coerceAtMost(stop)).coerceAtMost(end).coerceAtMost(size.width)
                if (to > x) drawRect(color, Offset(x, center.y - thick / 2), Size(to - x, thick))
            }
            val seen = if (moment >= start && moment < stop) moment else start
            part(start, seen, Tint.lamp)
            part(seen, oldest, Color.White.at(0.2f))
            part(maxOf(oldest, seen), now, Color.White.at(0.5f))
            part(maxOf(now, seen), stop, Color.White.at(0.2f))
        }
        if (programmes.isEmpty()) {
            // Without a guide, the hours themselves.
            var start = (from / HALF_HOUR).toLong() * HALF_HOUR
            while (start < from + span) {
                block(start, start + HALF_HOUR)
                start += HALF_HOUR
            }
        } else
            for (p in programmes) if (p.stop > from && p.start < from + span)
                block(p.start.toDouble(), p.stop.toDouble())
        handle(place(moment), near)
    }
}

private const val HALF_HOUR = 1800.0
