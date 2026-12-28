package app.canapp.player

import android.content.Context
import android.hardware.display.DisplayManager
import android.os.Build
import android.view.Surface
import android.view.SurfaceView
import androidx.annotation.OptIn
import androidx.annotation.RequiresApi
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import kotlin.math.abs

/** What films and channels are made of. */
private val RATES = listOf(23.976f, 24f, 25f, 29.97f, 30f, 50f, 59.94f, 60f)

/** Tells how many pictures there are in a second, from the times of those that come first. */
class Pace {
    private var first = 0L
    private var last = 0L
    private var count = 0

    /** Once, when it is known. */
    fun next(time: Long): Float? {
        if (count == 0 || time <= last || time - last > 200_000) {
            // The first one, or after a jump.
            if (count < ENOUGH) count = 0
            first = time
        }
        last = time
        if (++count != ENOUGH) return null
        val rate = (count - 1) * 1_000_000f / (last - first)
        return RATES.minBy { abs(it - rate) }.takeIf { abs(it - rate) < rate / 100 }
    }

    private companion object {
        const val ENOUGH = 48
    }
}

/**
 * Lets the television follow the film, for who chose that in its settings: 24 or 25 pictures a second move unevenly on
 * a screen that shows 60. Without that choice, the player only does it where nobody notices.
 */
@OptIn(UnstableApi::class)
fun followFrameRate(context: Context, player: ExoPlayer, view: SurfaceView) {
    if (Build.VERSION.SDK_INT < 31) return
    val wish = context.getSystemService(DisplayManager::class.java).matchContentFrameRateUserPreference
    if (wish != DisplayManager.MATCH_CONTENT_FRAMERATE_ALWAYS) return
    player.videoChangeFrameRateStrategy = C.VIDEO_CHANGE_FRAME_RATE_STRATEGY_OFF
    var pace = Pace()
    var of: Any? = null
    player.setVideoFrameMetadataListener { time, _, format, _ ->
        if (of !== format) pace = Pace()
        of = format
        pace.next(time)?.let { rate -> view.post { change(view.holder.surface, rate) } }
    }
}

@RequiresApi(31)
private fun change(surface: Surface, rate: Float) {
    if (surface.isValid)
        surface.setFrameRate(rate, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE, Surface.CHANGE_FRAME_RATE_ALWAYS)
}
