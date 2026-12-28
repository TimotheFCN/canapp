package app.canapp.pages

import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.canapp.app.Scrolls
import app.canapp.ui.LocalShape
import app.canapp.ui.Pinned

/** A page of sections. With a remote, the one with the focus moves to the top, and the bar leaves. */
@Composable
fun Sections(top: Dp = LocalShape.current.top, under: Boolean = false, content: LazyListScope.() -> Unit) {
    val shape = LocalShape.current
    val list = rememberLazyListState()
    Scrolls(list, { list.firstVisibleItemIndex > 0 || list.firstVisibleItemScrollOffset > 20 }) {
        list.animateScrollToItem(0)
    }
    val pinned =
        with(LocalDensity.current) {
            remember(list) {
                Pinned(36.dp.toPx(), top.toPx()) {
                    list.run {
                        if (firstVisibleItemIndex > 0) Float.MAX_VALUE else firstVisibleItemScrollOffset.toFloat()
                    }
                }
            }
        }
    CompositionLocalProvider(LocalBringIntoViewSpec provides if (shape.tv) pinned else LocalBringIntoViewSpec.current) {
        LazyColumn(
            (if (shape.tv || under) Modifier else Modifier.statusBarsPadding()).fillMaxSize(),
            list,
            contentPadding = PaddingValues(top = top, bottom = shape.bottom),
            verticalArrangement = Arrangement.spacedBy(if (shape.tv) 36.dp else 28.dp),
            content = content,
        )
    }
}
