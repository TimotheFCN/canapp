package app.canapp.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import app.canapp.R
import kotlinx.coroutines.launch

/**
 * Every choice and form over a page: from the side with a remote, from below on a phone. [content] is given what closes
 * it. While it leaves, the page behind is already the one that listens.
 */
@Composable
fun Sheet(title: String?, close: () -> Unit, content: @Composable ColumnScope.(leave: () -> Unit) -> Unit) {
    val tv = LocalShape.current.tv
    val immersed =
        ViewCompat.getRootWindowInsets(LocalView.current)?.isVisible(WindowInsetsCompat.Type.statusBars()) == false
    Dialog(close, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        // The sheet brings its own shade, that comes with it.
        val own = (LocalView.current.parent as? DialogWindowProvider)?.window
        DisposableEffect(own) {
            own?.setDimAmount(0f)
            // A window of its own brings the bars of the system back over a film.
            if (immersed)
                own?.run {
                    WindowCompat.getInsetsController(this, decorView).hide(WindowInsetsCompat.Type.systemBars())
                }
            onDispose {}
        }
        val there = remember { Animatable(0f) }
        val scope = rememberCoroutineScope()
        val leave: () -> Unit = {
            scope.launch {
                there.animateTo(0f, tween(130))
                close()
            }
        }
        val window = remember { WindowFocus() }
        LaunchedEffect(Unit) { there.animateTo(1f, tween(240, easing = Settle)) }
        BackHandler(onBack = leave)
        CompositionLocalProvider(LocalWindowFocus provides window) {
            Box(
                Modifier.fillMaxSize()
                    .windowFocus(window)
                    .drawBehind { drawRect(Color.Black, alpha = 0.5f * there.value) }
                    .pointerInput(Unit) { detectTapGestures { leave() } },
            ) {
                val place =
                    if (tv) Modifier.align(Alignment.CenterEnd).fillMaxHeight().width(380.dp)
                    else
                        Modifier.align(Alignment.BottomCenter).padding(top = 64.dp).widthIn(max = 640.dp).fillMaxWidth()
                Column(
                    place
                        .graphicsLayer {
                            if (tv) translationX = (1 - there.value) * size.width
                            else translationY = (1 - there.value) * size.height
                        }
                        .background(Tint.panel, if (tv) RoundedCornerShape(0) else RoundedCornerShape(20.dp, 20.dp))
                        .pointerInput(Unit) { detectTapGestures {} }
                        .then(if (tv) Modifier.padding(top = 32.dp) else Modifier.navigationBarsPadding().imePadding()),
                ) {
                    if (title != null)
                        Text(
                            title,
                            Modifier.padding(28.dp, if (tv) 0.dp else 22.dp, 28.dp, 14.dp),
                            Type.heading,
                            lines = 2,
                        )
                    CompositionLocalProvider(LocalPageFocus provides rememberPageFocus(takes = tv)) { content(leave) }
                }
            }
        }
    }
}

/** A line of a menu: a word, and perhaps more about it. */
@Composable
fun Line(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    more: String? = null,
    value: String? = null,
    icon: Int? = null,
    chosen: Boolean = false,
    rest: Color = Color.Transparent,
) =
    Pressable(onClick, modifier.fillMaxWidth(), rest = rest, padding = PaddingValues(16.dp, 10.dp)) { surface ->
        if (icon != null) Icon(icon, Modifier.padding(end = 12.dp), color = surface.quiet)
        Column(Modifier.weight(1f)) {
            Text(text, style = Type.button, color = surface.text, lines = 2)
            if (more != null) Text(more, style = Type.small, color = surface.quiet, lines = 2)
        }
        if (value != null) Text(value, Modifier.padding(start = 12.dp), Type.small, surface.quiet, lines = 1)
        if (chosen) Icon(R.drawable.ic_check, Modifier.padding(start = 12.dp), 18.dp, surface.text)
    }

/** One among many. */
@Composable
fun <T> Menu(title: String, of: List<Choice<T>>, value: T, choose: (T) -> Unit, close: () -> Unit) =
    Sheet(title, close) { leave ->
        Options(of, value) {
            choose(it)
            leave()
        }
    }

@Composable
fun <T> ColumnScope.Options(of: List<Choice<T>>, value: T, choose: (T) -> Unit) {
    val chosen = of.indexOfFirst { it.id == value }.coerceAtLeast(0)
    LazyColumn(
        Modifier.weight(1f, fill = false).heightIn(max = 560.dp),
        rememberLazyListState((chosen - 3).coerceAtLeast(0)),
        contentPadding = PaddingValues(12.dp, 4.dp, 12.dp, 24.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        itemsIndexed(of, key = { i, _ -> i }) { i, one ->
            Line(
                one.text,
                { choose(one.id) },
                Modifier.place("$i", first = i == chosen),
                one.more,
                chosen = one.id == value,
            )
        }
    }
}
