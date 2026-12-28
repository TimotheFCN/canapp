package app.canapp.ui

import android.annotation.SuppressLint
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusEventModifierNode
import androidx.compose.ui.focus.FocusRequesterModifierNode
import androidx.compose.ui.focus.FocusState
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.focus.requestFocus
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.node.CompositionLocalConsumerModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.currentValueOf
import androidx.compose.ui.node.requireLayoutCoordinates
import androidx.compose.ui.platform.InspectorInfo
import androidx.compose.ui.relocation.BringIntoViewModifierNode
import androidx.compose.ui.relocation.bringIntoView
import androidx.compose.ui.unit.toSize
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * Where a remote is on one page. Pages leave the composition when another one opens over them: the one that was pressed
 * is found again by its name, once it is back.
 */
class PageFocus(private val left: String? = null) {
    private var last = left
    private val places = LinkedHashMap<String, PlaceNode>()
    private var first: String? = null
    /** Asked to take the focus before there was anything to give it to. */
    private var waiting = false
    /** What had the focus is gone, and the page may still be there. */
    internal val lost = Channel<Unit>(Channel.CONFLATED)

    /** As the page opens. By then, its window may have given the focus to whatever comes first. */
    internal fun open() {
        last = left
        enter()
    }

    /** Goes where this page was left, or where it starts. */
    fun enter() {
        val place = places[last] ?: places[first].takeIf { last == null }
        waiting = place?.requestFocus() != true
    }

    /** What was left may be gone. */
    internal fun settle() {
        if (!waiting) return
        val place = places[last] ?: places[first] ?: places.values.firstOrNull() ?: return
        waiting = !place.requestFocus()
    }

    internal fun attached(node: PlaceNode) {
        places[node.name] = node
        if (node.first && first !in places) first = node.name
        if (waiting && node.name == (last ?: first)) node.coroutineScope.launch { if (waiting) enter() }
    }

    internal fun detached(node: PlaceNode) {
        if (places[node.name] === node) places.remove(node.name)
        if (node.name == last) lost.trySend(Unit)
    }

    internal fun recover() {
        waiting = true
        settle()
    }

    internal fun focused(node: PlaceNode) {
        waiting = false
        last = node.name
    }

    companion object {
        val Saver = Saver<PageFocus, String>(save = { it.last }, restore = { PageFocus(it) })
    }
}

val LocalPageFocus = staticCompositionLocalOf { PageFocus() }

/** Whether anything in a window has the focus. */
class WindowFocus {
    internal var there = false
}

val LocalWindowFocus = staticCompositionLocalOf { WindowFocus() }

/** On what holds all of a window. */
fun Modifier.windowFocus(window: WindowFocus) = onFocusChanged { window.there = it.hasFocus }

/** [takes]: whether the page takes the focus as it opens. */
@Composable
fun rememberPageFocus(takes: Boolean): PageFocus {
    val focus = rememberSaveable(saver = PageFocus.Saver) { PageFocus() }
    val now = remember { takes }
    val window = LocalWindowFocus.current
    LaunchedEffect(focus) {
        for (one in focus.lost) {
            // What replaces it comes with the same frame.
            withFrameNanos {}
            if (!window.there) focus.recover()
        }
    }
    LaunchedEffect(focus) {
        if (!now) return@LaunchedEffect
        focus.open()
        repeat(20) {
            delay(250)
            focus.settle()
        }
    }
    return focus
}

/** Something a remote can stand on, by a [name] that no other has on the page. [first]: where the page starts. */
fun Modifier.place(name: String, first: Boolean = false) = this then PlaceElement(name, first)

private data class PlaceElement(val name: String, val first: Boolean) : ModifierNodeElement<PlaceNode>() {
    override fun create() = PlaceNode(name, first)

    override fun update(node: PlaceNode) = node.rename(name, first)

    override fun InspectorInfo.inspectableProperties() {
        this.name = "place"
    }
}

internal class PlaceNode(var name: String, var first: Boolean) :
    Modifier.Node(), FocusRequesterModifierNode, FocusEventModifierNode, CompositionLocalConsumerModifierNode {
    private var page: PageFocus? = null

    // A page keeps the same one for as long as it is there.
    @SuppressLint("SuspiciousCompositionLocalModifierRead")
    override fun onAttach() {
        page = currentValueOf(LocalPageFocus).also { it.attached(this) }
    }

    override fun onDetach() {
        page?.detached(this)
        page = null
    }

    fun rename(name: String, first: Boolean) {
        if (name == this.name && first == this.first) return
        page?.detached(this)
        this.name = name
        this.first = first
        page?.attached(this)
    }

    override fun onFocusEvent(focusState: FocusState) {
        if (focusState.hasFocus) page?.focused(this)
    }

    fun requestFocus(): Boolean = (this as FocusRequesterModifierNode).requestFocus()
}

/**
 * A part of a page that is looked at as a whole: when something in it takes the focus, all of it comes into view, with
 * its heading. Left and right end where it does.
 */
fun Modifier.section() =
    this.then(SectionElement)
        .focusProperties {
            onExit = {
                val aside =
                    requestedFocusDirection == FocusDirection.Left || requestedFocusDirection == FocusDirection.Right
                if (aside) cancelFocusChange()
            }
        }
        .focusGroup()

private data object SectionElement : ModifierNodeElement<SectionNode>() {
    override fun create() = SectionNode()

    override fun update(node: SectionNode) = Unit

    override fun InspectorInfo.inspectableProperties() {
        name = "section"
    }
}

private class SectionNode : Modifier.Node(), BringIntoViewModifierNode {
    override suspend fun bringIntoView(childCoordinates: LayoutCoordinates, boundsProvider: () -> Rect?) =
        bringIntoView {
            Rect(Offset.Zero, requireLayoutCoordinates().size.toSize())
        }
}

/**
 * The one with the focus always stands at the same distance from the start, and the others pass by. The first one,
 * which is [first] from the start before anything has [moved], goes back there.
 */
class Pinned(private val start: Float, private val first: Float = start, private val moved: () -> Float = { 0f }) :
    BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float) =
        offset - if (offset + moved() <= first + 1) first else start
}
