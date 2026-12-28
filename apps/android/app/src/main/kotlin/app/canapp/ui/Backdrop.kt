package app.canapp.ui

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.ComposeShader
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.Shader
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.core.graphics.createBitmap
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.request.transformations
import coil3.size.Size
import coil3.transform.Transformation

/** A large picture that ends softly where the text and the rest of the page are. */
@Composable
fun Backdrop(picture: String?, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    Crossfade(picture, modifier, tween(350), "backdrop") { one ->
        if (one != null)
            AsyncImage(
                remember(one) { backdrop(context, one) },
                contentDescription = null,
                LocalImages.current,
                Modifier.fillMaxSize(),
                contentScale = ContentScale.FillBounds,
            )
    }
}

fun backdrop(context: android.content.Context, picture: String) =
    ImageRequest.Builder(context).data(picture).size(1280, 720).transformations(Fading).build()

/** The fade is part of the picture: a mask would cost a second drawing of half of the screen, on every frame. */
private object Fading : Transformation() {
    override val cacheKey = "fading"

    override suspend fun transform(input: Bitmap, size: Size): Bitmap {
        val (w, h) = input.width.toFloat() to input.height.toFloat()
        val clear = 0
        val full = 0xFF shl 24
        fun fade(x: Float, y: Float, vararg colours: Int) =
            LinearGradient(0f, 0f, x, y, colours, null, Shader.TileMode.CLAMP)
        val left = fade(w * 0.62f, 0f, clear, 0x40 shl 24, 0xC0 shl 24, full)
        val bottom =
            LinearGradient(0f, h, 0f, h * 0.4f, intArrayOf(clear, 0x70 shl 24, full), null, Shader.TileMode.CLAMP)
        val both = ComposeShader(left, bottom, PorterDuff.Mode.DST_IN)
        val picture = BitmapShader(input, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
        val output = createBitmap(input.width, input.height)
        val paint = Paint().apply { shader = ComposeShader(both, picture, PorterDuff.Mode.SRC_IN) }
        Canvas(output).drawPaint(paint)
        return output
    }
}
