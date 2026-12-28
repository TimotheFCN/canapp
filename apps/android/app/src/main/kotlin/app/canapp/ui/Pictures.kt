package app.canapp.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.canapp.R
import app.canapp.api.Platform
import app.canapp.api.Title
import app.canapp.data.Server
import coil3.ImageLoader
import coil3.compose.AsyncImage

val LocalImages = staticCompositionLocalOf<ImageLoader> { error("used outside of the app") }
val LocalServer = staticCompositionLocalOf<Server> { error("used before a server is known") }

/** Large pictures come from a service that offers several sizes. */
enum class Width(val word: String) {
    Small("w342"),
    Middle("w500"),
    Large("w1280"),
}

private val SIZED = Regex("(image\\.tmdb\\.org/t/p/)[^/]+/")

fun sized(url: String?, width: Width): String? =
    url?.replace("http://image.tmdb", "https://image.tmdb")?.replace(SIZED, "$1${width.word}/")

/** [name] is there instead when there is no picture. */
@Composable
fun Picture(
    url: String?,
    modifier: Modifier = Modifier,
    name: String? = null,
    scale: ContentScale = ContentScale.Crop,
    behind: Color = Tint.fill,
) {
    var missing by remember(url) { mutableStateOf(url == null) }
    Box(modifier.background(behind), Alignment.Center) {
        if (!missing)
            AsyncImage(
                url,
                contentDescription = null,
                LocalImages.current,
                Modifier.fillMaxSize(),
                contentScale = scale,
                onError = { missing = true },
            )
        else if (name != null) Text(name, Modifier.padding(8.dp), Type.name, lines = 3, align = TextAlign.Center)
        else Image(painterResource(R.drawable.sofa), null, Modifier.size(36.dp, 22.dp).graphicsLayer { alpha = 0.4f })
    }
}

/** [small]: in a line, where its name is beside it. */
@Composable
fun ChannelLogo(channel: Title, profile: Long, modifier: Modifier = Modifier, small: Boolean = false) {
    val url = if (channel.image == null) null else LocalServer.current.logo(channel.id, profile)
    val inside = Modifier.fillMaxSize().padding(if (small) 6.dp else 12.dp)
    val name = if (small) channel.name.take(1) else channel.name
    Box(modifier.clip(Round.card).background(Tint.panel)) {
        Picture(url, inside, name, ContentScale.Fit, Color.Transparent)
    }
}

/** The square picture that people know a platform by. */
@Composable
fun PlatformLogo(platform: Platform, size: Dp, modifier: Modifier = Modifier) =
    Picture(platform.logo, modifier.size(size).clip(RoundedCornerShape(size / 5)), platform.name)

@Composable
fun Icon(id: Int, modifier: Modifier = Modifier, size: Dp = 20.dp, color: Color = Tint.text) =
    Image(painterResource(id), null, modifier.size(size), colorFilter = ColorFilter.tint(color))

@Composable
fun Avatar(name: String, colour: Int, size: Dp, modifier: Modifier = Modifier) =
    Box(modifier.size(size).clip(CircleShape).background(Tint.of(colour)), Alignment.Center) {
        val initial = name.trim().let { if (it.isEmpty()) "" else it.substring(0, it.offsetByCodePoints(0, 1)) }
        val size = (size.value * 0.44f).sp
        Text(initial.uppercase(), style = Type.button.copy(fontSize = size, lineHeight = size), color = Tint.ink)
    }

/** How far something is. */
@Composable
fun Bar(share: Float, modifier: Modifier = Modifier) =
    Box(modifier.clip(CircleShape).background(Tint.fillMost)) {
        Box(Modifier.fillMaxWidth(share.coerceIn(0f, 1f)).fillMaxSize().background(Tint.lamp))
    }
