package app.canapp.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.canapp.R

/**
 * The living room at night, as in the web app: surfaces are quiet, the pictures are what shines. The colour of the lamp
 * means "act here" and where one is in time. What is chosen is white.
 */
object Tint {
    val wall = Color(0xFF090B11)
    val text = Color(0xFFF9FAFC)
    val quiet = Color(0xFFC1C4CD)
    val ink = Color(0xFF13151F)
    val lamp = Color(0xFFFFD030)
    val onLamp = Color(0xFF311D00)
    val alert = Color(0xFFFF8E8B)
    /** What opens over the page. */
    val panel = Color(0xFF20222B)
    /** Of the light in the room, while nobody is there. */
    val door = Color(0xFFE49E22)

    /** Light on a surface: what is under it stays visible. */
    val fill = Color(0x14FFFFFF)
    val fillMore = Color(0x24FFFFFF)
    val fillMost = Color(0x38FFFFFF)

    /** What a person chooses among. It lights their pages. */
    val people =
        listOf(
            Color(0xFFFA695E),
            Color(0xFFFE973B),
            Color(0xFF4BD27C),
            Color(0xFF28CBDA),
            Color(0xFF6398FD),
            Color(0xFFE86EC4),
        )

    fun of(colour: Int) = people[colour.mod(people.size)]
}

@OptIn(ExperimentalTextApi::class)
private fun onest(weight: Int) =
    FontFamily(
        Font(
            R.font.onest,
            FontWeight(weight),
            variationSettings = FontVariation.Settings(FontVariation.weight(weight)),
        ),
    )

object Type {
    private val regular = onest(450)
    private val strong = onest(600)
    private val heavy = onest(700)

    val small = TextStyle(fontFamily = regular, fontSize = 14.sp, lineHeight = 19.sp)
    val body = TextStyle(fontFamily = regular, fontSize = 16.sp, lineHeight = 23.sp)
    val name = TextStyle(fontFamily = strong, fontSize = 15.sp, lineHeight = 20.sp)
    val button = TextStyle(fontFamily = strong, fontSize = 16.sp, lineHeight = 20.sp)
    val heading = TextStyle(fontFamily = strong, fontSize = 20.sp, lineHeight = 26.sp)
    val page = TextStyle(fontFamily = heavy, fontSize = 28.sp, lineHeight = 34.sp, letterSpacing = (-0.4).sp)
    val title = TextStyle(fontFamily = heavy, fontSize = 40.sp, lineHeight = 44.sp, letterSpacing = (-0.9).sp)
    /** Times that change without moving what is beside them. */
    val clock = small.copy(fontFeatureSettings = "tnum")
}

/** How things are placed on this kind of screen. */
class Shape(
    /** Moved in with a remote, from a sofa. */
    val tv: Boolean,
    /** Free space left and right of everything. */
    val edge: Dp,
    /** Under the bar at the top. */
    val top: Dp,
    /** Over the places at the bottom of a phone. */
    val bottom: Dp,
    val poster: Dp,
    val still: Dp,
) {
    companion object {
        val Tv = Shape(tv = true, edge = 48.dp, top = 84.dp, bottom = 40.dp, poster = 124.dp, still = 216.dp)
        val Hand = Shape(tv = false, edge = 18.dp, top = 12.dp, bottom = 88.dp, poster = 116.dp, still = 232.dp)
    }
}

val LocalShape = staticCompositionLocalOf { Shape.Tv }

/** Arrives quickly and settles, without going past. */
val Settle = CubicBezierEasing(0.2f, 0.9f, 0.25f, 1f)

@Composable
fun Text(
    text: String,
    modifier: Modifier = Modifier,
    style: TextStyle = Type.body,
    color: Color = Tint.text,
    lines: Int = Int.MAX_VALUE,
    align: TextAlign = TextAlign.Unspecified,
) =
    BasicText(
        text,
        modifier,
        if (align == TextAlign.Unspecified) style else style.copy(textAlign = align),
        color = { color },
        maxLines = lines,
        overflow = TextOverflow.Ellipsis,
    )

/** Round enough to be soft, as large as what it is around. */
object Round {
    val card = RoundedCornerShape(10.dp)
    val button = RoundedCornerShape(12.dp)
    val panel = RoundedCornerShape(20.dp)
}
