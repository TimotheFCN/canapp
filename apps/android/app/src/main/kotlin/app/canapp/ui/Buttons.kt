package app.canapp.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape as Outline
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** What a surface that can be pressed is made of now. */
data class Surface(val behind: Color, val text: Color, val quiet: Color)

private val ACT = Surface(Tint.lamp, Tint.onLamp, Tint.onLamp)
private val CHOSEN = Surface(Color.White, Tint.ink, Tint.ink)

/**
 * A surface that can be pressed. With a remote, the one with the focus is the only one in the colour of the lamp. Under
 * a finger there is no focus, so the [main] one is.
 */
@Composable
fun Pressable(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    main: Boolean = false,
    chosen: Boolean = false,
    rest: Color = Tint.fill,
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
    shape: Outline = Round.button,
    padding: PaddingValues = PaddingValues(horizontal = 18.dp, vertical = 11.dp),
    content: @Composable RowScope.(Surface) -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val pressed by source.collectIsPressedAsState()
    val tv = LocalShape.current.tv
    val surface =
        when {
            focused || (main && !tv) -> ACT
            chosen -> CHOSEN
            else -> Surface(if (main) Tint.fillMost else rest, Tint.text, Tint.quiet)
        }
    Row(
        modifier
            .graphicsLayer {
                alpha = if (enabled) 1f else 0.45f
                scaleX = if (pressed) 0.97f else 1f
                scaleY = scaleX
            }
            .clip(shape)
            .background(surface.behind)
            .combinedClickable(
                source,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onLongClick = onLongClick,
                onClick = onClick,
            )
            .semantics { if (chosen) selected = true }
            .heightIn(min = if (tv) 44.dp else 48.dp)
            .padding(padding),
        horizontalArrangement = Arrangement.Start,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        content(surface)
    }
}

@Composable
fun Button(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: Int? = null,
    main: Boolean = false,
    chosen: Boolean = false,
    rest: Color = Tint.fillMore,
    enabled: Boolean = true,
) =
    Pressable(onClick, modifier, main, chosen, rest, enabled) { surface ->
        if (icon != null) {
            Icon(icon, size = 18.dp, color = surface.text)
            Spacer(Modifier.width(9.dp))
        }
        Text(text, style = Type.button, color = surface.text, lines = 1)
    }

/** For what everyone knows by its sign. [label] is for those who cannot see it. */
@Composable
fun RoundButton(
    icon: Int,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    rest: Color = Color.Transparent,
    enabled: Boolean = true,
    size: Dp = 22.dp,
) =
    Pressable(
        onClick,
        modifier.semantics { contentDescription = label },
        rest = rest,
        enabled = enabled,
        shape = CircleShape,
        padding = PaddingValues(12.dp),
    ) {
        Icon(icon, size = size, color = it.text)
    }

/** Where the focus goes as it comes into a group for the first time. */
fun Modifier.beginIf(here: Boolean, begin: FocusRequester) = if (here) focusRequester(begin) else this

class Choice<out T>(val id: T, val text: String, val more: String? = null)

/** One among a few, side by side. What is chosen is white. [shown]: the one that must be in sight. */
@Composable
fun <T> Choices(
    of: List<Choice<T>>,
    value: T,
    choose: (T) -> Unit,
    modifier: Modifier = Modifier,
    name: String = "choice",
    edge: PaddingValues = PaddingValues(horizontal = LocalShape.current.edge),
    shown: Int = of.indexOfFirst { it.id == value },
) {
    val list = rememberLazyListState((shown - 1).coerceAtLeast(0))
    val begin = remember { FocusRequester() }
    LazyRow(
        modifier.focusRestorer(begin),
        list,
        contentPadding = edge,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        itemsIndexed(of, key = { i, _ -> i }) { _, one ->
            Pressable(
                { choose(one.id) },
                Modifier.beginIf(one.id == value, begin).place("$name ${one.id}"),
                chosen = one.id == value,
                padding = PaddingValues(horizontal = 16.dp, vertical = 9.dp),
            ) {
                Text(one.text, style = Type.button, color = it.text, lines = 1)
            }
        }
    }
}

/** What is chosen for one question, which opens the others. */
@Composable
fun Pick(label: String, value: String, onClick: () -> Unit, modifier: Modifier = Modifier) =
    Pressable(onClick, modifier) { surface ->
        Text(label, style = Type.small, color = surface.quiet, lines = 1)
        Spacer(Modifier.width(8.dp))
        Text(value, Modifier.weight(1f, fill = false), Type.button, surface.text, lines = 1)
        Spacer(Modifier.width(6.dp))
        Icon(app.canapp.R.drawable.ic_chevron_down, Modifier.size(16.dp), color = surface.text)
    }
