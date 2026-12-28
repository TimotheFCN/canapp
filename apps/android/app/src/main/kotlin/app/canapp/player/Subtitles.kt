package app.canapp.player

import android.view.accessibility.CaptioningManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import app.canapp.data.Server
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Text
import app.canapp.ui.Type
import java.io.IOException
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.delay

data class Cue(val start: Double, val end: Double, val text: String)

private val TIMES = Regex("([\\d:.]+)\\s+-->\\s+([\\d:.]+)")
private val TAG = Regex("<[^>]*>")

private fun seconds(clock: String) =
    clock.split(':').fold(0.0) { all, part -> all * 60 + (part.toDoubleOrNull() ?: 0.0) }

/** Reads WebVTT. The last line may still be incomplete: it comes next time. */
fun cuesOf(vtt: String): List<Cue> =
    vtt.replace("\r", "").split("\n\n").mapNotNull { block ->
        val lines = block.split('\n')
        val at = lines.indexOfFirst { "-->" in it }
        val times = lines.getOrNull(at)?.let(TIMES::find) ?: return@mapNotNull null
        val text =
            lines
                .drop(at + 1)
                .joinToString("\n")
                .replace(TAG, "")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&nbsp;", " ")
                .replace("&amp;", "&")
                .trim()
        if (text.isEmpty()) null else Cue(seconds(times.groupValues[1]), seconds(times.groupValues[2]), text)
    }

/** The file grows while the film is being received: often read at first, until it is well ahead. */
private suspend fun follow(server: Server, address: String, playback: Playback, tell: (List<Cue>) -> Unit) {
    while (true) {
        val cues =
            try {
                server.exchange("GET", address, emptyList(), null) { _, text -> cuesOf(text) }
            } catch (_: IOException) {
                emptyList()
            }
        if (cues.isNotEmpty()) tell(cues)
        delay(if ((cues.lastOrNull()?.end ?: 0.0) < playback.position() + 60) 2.5.seconds else 15.seconds)
    }
}

@Composable
fun Subtitles(playback: Playback, address: String, modifier: Modifier = Modifier) {
    val server = LocalServer.current
    val tv = LocalShape.current.tv
    var cues by remember(address) { mutableStateOf(emptyList<Cue>()) }
    var text by remember(address) { mutableStateOf("") }
    LaunchedEffect(address) { follow(server, address, playback) { cues = it } }
    LaunchedEffect(cues) {
        while (true) {
            val now = playback.position()
            text = cues.filter { now >= it.start && now < it.end }.joinToString("\n") { it.text }
            delay(100.milliseconds)
        }
    }
    if (text.isEmpty()) return
    // As large as the person asked in the settings of the device.
    val context = LocalContext.current
    val style = remember {
        val scale = context.getSystemService(CaptioningManager::class.java)?.fontScale ?: 1f
        val size = Type.heading.fontSize * (if (tv) 1.3f else 1f) * scale
        Type.heading.copy(fontSize = size, lineHeight = size * 1.3f, shadow = Shadow(Color.Black, Offset(0f, 3f), 12f))
    }
    Text(text, modifier, style, align = TextAlign.Center)
}
