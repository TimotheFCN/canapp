package app.canapp.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.node.invalidateDraw
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/**
 * How a picture says that the remote is on it: it comes closer, with a ring in the colour that means "act here". Under
 * a finger, it gives way a little. Only drawn again, never laid out or composed again.
 */
data class Look(private val radius: Dp, private val closer: Float = 1.07f) : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode =
        LookNode(interactionSource, radius, closer)
}

private class LookNode(private val source: InteractionSource, private val radius: Dp, private val closer: Float) :
    Modifier.Node(), DrawModifierNode {
    private val near = Animatable(0f)
    private val pressed = Animatable(0f)

    override fun onAttach() {
        coroutineScope.launch {
            source.interactions.collect {
                when (it) {
                    is FocusInteraction.Focus -> launch { near.animateTo(1f, tween(180, easing = Settle)) }
                    is FocusInteraction.Unfocus -> launch { near.animateTo(0f, tween(140)) }
                    is PressInteraction.Press -> launch { pressed.animateTo(1f, tween(80)) }
                    is PressInteraction.Release,
                    is PressInteraction.Cancel -> launch { pressed.animateTo(0f, tween(160)) }
                }
                invalidateDraw()
            }
        }
    }

    override fun ContentDrawScope.draw() {
        val near = near.value
        val size = (1 + (closer - 1) * near) * (1 - 0.03f * pressed.value)
        if (size == 1f) return drawContent()
        scale(size) {
            this@draw.drawContent()
            if (near == 0f) return@scale
            val out = (GAP + WIDTH / 2).toPx()
            drawRoundRect(
                Tint.lamp,
                topLeft = Offset(-out, -out),
                size = Size(this.size.width + 2 * out, this.size.height + 2 * out),
                cornerRadius = CornerRadius(radius.toPx() + out),
                style = Stroke(WIDTH.toPx()),
                alpha = near,
            )
        }
    }

    private companion object {
        val GAP = 3.dp
        val WIDTH = 3.dp
    }
}
