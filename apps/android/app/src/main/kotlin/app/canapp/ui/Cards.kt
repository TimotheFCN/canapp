package app.canapp.ui

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Channel
import app.canapp.api.Programme
import app.canapp.api.Title
import app.canapp.data.Clock
import app.canapp.data.LocalWords

/** A picture that can be pressed, with its [name] under it. */
@Composable
fun Card(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    ratio: Float,
    name: String?,
    more: String? = null,
    onLongClick: (() -> Unit)? = null,
    picture: @Composable BoxScope.() -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    // The ring is around the picture, but the name can be pressed too.
    Column(modifier.combinedClickable(source, null, onLongClick = onLongClick, onClick = onClick)) {
        Box(Modifier.fillMaxWidth().aspectRatio(ratio).indication(source, LOOK).clip(Round.card), content = picture)
        if (name == null) return@Column
        Spacer(Modifier.height(if (LocalShape.current.tv) 13.dp else 8.dp))
        Text(
            name,
            style = Type.name,
            color = if (focused || !LocalShape.current.tv) Tint.text else Tint.quiet,
            lines = 1,
        )
        if (more != null) Text(more, style = Type.small, color = Tint.quiet, lines = 1)
    }
}

private val LOOK = Look(10.dp)

/** A film or series. */
@Composable
fun Poster(title: Title, onClick: () -> Unit, modifier: Modifier = Modifier) =
    Card(onClick, modifier, 2 / 3f, title.name, title.year?.toString()) {
        Picture(sized(title.image, Width.Small), Modifier.fillMaxSize(), title.name)
    }

/** A channel, and what is on. */
@Composable
fun OnNow(channel: Channel, profile: Long, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val t = LocalWords.current
    val now = channel.now
    Card(
        onClick,
        modifier,
        16 / 9f,
        now?.title ?: channel.title.name,
        if (now != null) "${channel.title.name}, ${t(R.string.until, t.time(now.stop))}" else t(R.string.no_guide),
    ) {
        ChannelLogo(channel.title, profile, Modifier.fillMaxSize())
        if (now != null) OnAir(now, Modifier.align(Alignment.BottomCenter).padding(8.dp))
    }
}

/** How far a programme is. */
@Composable
fun OnAir(now: Programme, modifier: Modifier = Modifier) =
    Bar(((Clock.present() - now.start) / (now.stop - now.start)).toFloat(), modifier.fillMaxWidth().height(4.dp))

/**
 * A line of cards with its heading. [onMore] leads to the rest of them: under a finger next to the heading, with a
 * remote at the end, where one is when nothing was right. [start]: the card to begin with.
 */
@Composable
fun <T> Shelf(
    heading: String?,
    items: List<T>,
    name: (T) -> String,
    width: Dp,
    modifier: Modifier = Modifier,
    start: Int = 0,
    onMore: (() -> Unit)? = null,
    card: @Composable (item: T, modifier: Modifier) -> Unit,
) {
    val shape = LocalShape.current
    val more = LocalWords.current(R.string.see_all)
    Column(modifier.section()) {
        if (heading != null) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = shape.edge),
                Arrangement.SpaceBetween,
                Alignment.CenterVertically,
            ) {
                Text(heading, Modifier.weight(1f), Type.heading, lines = 1)
                if (onMore != null && !shape.tv) Button(more, onMore, rest = Color.Transparent)
            }
            Spacer(Modifier.height(if (shape.tv) 16.dp else 8.dp))
        }
        val pinned = with(LocalDensity.current) { remember(shape) { Pinned(shape.edge.toPx()) } }
        val default = LocalBringIntoViewSpec.current
        val begin = remember { FocusRequester() }
        CompositionLocalProvider(LocalBringIntoViewSpec provides if (shape.tv) pinned else default) {
            LazyRow(
                Modifier.focusRestorer(begin),
                rememberLazyListState(start),
                contentPadding = PaddingValues(horizontal = shape.edge),
                horizontalArrangement = Arrangement.spacedBy(if (shape.tv) 20.dp else 12.dp),
            ) {
                itemsIndexed(items, key = { _, it -> name(it) }) { i, it ->
                    card(
                        it,
                        Modifier.width(width).beginIf(i == start, begin).place("$heading ${name(it)}", i == start),
                    )
                }
                if (onMore != null && shape.tv)
                    item(more) { Button(more, onMore, Modifier.place("$heading $more").height(56.dp)) }
            }
        }
    }
}
