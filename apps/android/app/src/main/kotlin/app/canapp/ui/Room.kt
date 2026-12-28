package app.canapp.ui

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.Shader
import androidx.collection.LruCache
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.IntSize
import androidx.core.graphics.createBitmap
import androidx.core.graphics.scale
import androidx.core.graphics.withSave
import androidx.core.graphics.withTranslation
import coil3.ImageLoader
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.size.Precision
import coil3.toBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** What is on the screen lights the room. The last part of a page that says so is the one that counts. */
class Lights {
    internal val lights = mutableStateListOf<Light>()

    /** A picture by its address, or a colour. */
    internal class Light(val from: Any)
}

private val LocalRoom = staticCompositionLocalOf { Lights() }

/** Lights the room with this picture or colour, as long as this is there. */
@Composable
private fun Lit(from: Any?) {
    val room = LocalRoom.current
    DisposableEffect(from) {
        val light = from?.let(Lights::Light)
        if (light != null) room.lights += light
        onDispose { if (light != null) room.lights -= light }
    }
}

@Composable fun LitBy(picture: String?) = Lit(picture)

@Composable fun LitBy(colour: Color) = Lit(colour)

@Composable
fun Room(content: @Composable BoxScope.() -> Unit) {
    val room = remember { Lights() }
    val images = LocalImages.current
    val context = LocalContext.current
    var under by remember { mutableStateOf<ImageBitmap?>(null) }
    var over by remember { mutableStateOf<ImageBitmap?>(null) }
    val up = remember { Animatable(0f) }
    val wanted = room.lights.lastOrNull()?.from ?: Tint.door
    LaunchedEffect(wanted) {
        // Who only passes over a picture does not change the room.
        if (over != null) delay(150)
        val light =
            PAINTED[wanted]
                ?: withContext(Dispatchers.Default) {
                        if (wanted is Color) paint(wanted)
                        else images.small(ImageRequest.Builder(context).data(wanted))?.let(::paint)
                    }
                    ?.also { PAINTED.put(wanted, it) }
                ?: return@LaunchedEffect
        if (light === over) return@LaunchedEffect
        under = over
        up.snapTo(0f)
        over = light
        up.animateTo(1f, tween(500))
        under = null
    }
    val window = LocalWindowFocus.current
    CompositionLocalProvider(LocalRoom provides room) {
        Box(
            Modifier.fillMaxSize().windowFocus(window).drawBehind {
                val size = IntSize(size.width.toInt(), size.height.toInt())
                under?.let { drawImage(it, dstSize = size) }
                over?.let { drawImage(it, dstSize = size, alpha = up.value) }
            },
            content = content,
        )
    }
}

/** Made as large as the screen, it is soft without a blur. */
private const val SIZE = 64
private val PAINTED = LruCache<Any, ImageBitmap>(24)
private const val WALL = 0x090B11

private suspend fun ImageLoader.small(request: ImageRequest.Builder): Bitmap? {
    val result = execute(request.size(SIZE).precision(Precision.INEXACT).allowHardware(false).build())
    return (result as? SuccessResult)?.image?.toBitmap()
}

private fun paint(colour: Color) = painted { canvas ->
    // One lamp on the left above the screen, one on its right.
    for ((x, y, share) in listOf(Triple(0.12f, -0.12f, 0.62f), Triple(1.04f, 0.34f, 0.3f))) {
        val paint = Paint()
        val light = colour.copy(alpha = share).toArgb()
        paint.shader = RadialGradient(0f, 0f, 0.56f, light, light and 0xFFFFFF, Shader.TileMode.CLAMP)
        canvas.withTranslation(x * SIZE, y * SIZE) {
            scale(SIZE.toFloat(), SIZE * 1.4f)
            drawRect(-9f, -9f, 9f, 9f, paint)
        }
    }
}

private fun paint(picture: Bitmap) = painted { canvas ->
    // A few points of colour, made larger step by step, which leaves no edges.
    var soft = picture.scale(12, 12).scale(5, 5)
    while (soft.width < SIZE) soft = soft.scale(soft.width * 2, soft.height * 2)
    val strong = Paint(Paint.FILTER_BITMAP_FLAG)
    strong.colorFilter = ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(2.4f) })
    canvas.scale(SIZE / soft.width.toFloat(), SIZE / soft.height.toFloat())
    canvas.drawBitmap(soft, 0f, 0f, strong)
    canvas.drawColor(0x4D shl 24)
}

private fun painted(light: (Canvas) -> Unit): ImageBitmap {
    val bitmap = createBitmap(SIZE, SIZE)
    val canvas = Canvas(bitmap)
    canvas.drawColor(wall(1f))
    canvas.withSave { light(this) }
    // Less light towards the bottom, where there is more to read.
    val shade = Paint(Paint.DITHER_FLAG)
    val colours = intArrayOf(wall(0.3f), wall(0.62f), wall(0.8f))
    shade.shader =
        LinearGradient(0f, 0f, 0f, SIZE.toFloat(), colours, floatArrayOf(0f, 0.65f, 1f), Shader.TileMode.CLAMP)
    canvas.drawPaint(shade)
    return bitmap.asImageBitmap()
}

private fun wall(share: Float) = ((share * 255).toInt() shl 24) or WALL
