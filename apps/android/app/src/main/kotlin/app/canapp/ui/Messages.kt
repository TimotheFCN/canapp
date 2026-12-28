package app.canapp.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.data.LocalWords

/** What happened, and what to do next. */
@Composable
fun Message(
    title: String,
    modifier: Modifier = Modifier,
    hint: String? = null,
    icon: Int? = null,
    actions: (@Composable () -> Unit)? = null,
) =
    Box(modifier.fillMaxSize().padding(LocalShape.current.edge), Alignment.Center) {
        Column(Modifier.widthIn(max = 460.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            if (icon != null) {
                Icon(icon, size = 36.dp, color = Tint.quiet)
                Spacer(Modifier.height(14.dp))
            }
            Text(title, style = Type.heading, align = TextAlign.Center)
            if (hint != null) {
                Spacer(Modifier.height(8.dp))
                Text(hint, color = Tint.quiet, align = TextAlign.Center)
            }
            if (actions != null) {
                Spacer(Modifier.height(if (icon == null) 14.dp else 24.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { actions() }
            }
        }
    }

@Composable
fun Failed(retry: () -> Unit, modifier: Modifier = Modifier, title: String? = null) {
    val t = LocalWords.current
    Message(title ?: t(R.string.wrong), modifier, t(R.string.wrong_hint)) {
        Button(t(R.string.retry), retry, Modifier.place("retry", first = true), main = true)
    }
}

/** Where a line of cards is on its way. */
@Composable
fun ShelfWaiting(width: Dp = LocalShape.current.poster, ratio: Float = 2 / 3f) {
    val shape = LocalShape.current
    Column(Modifier.padding(start = shape.edge)) {
        Box(Modifier.width(180.dp).height(22.dp).clip(Round.card).background(Tint.fill))
        Spacer(Modifier.height(18.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            repeat(7) { Box(Modifier.width(width).aspectRatio(ratio).clip(Round.card).background(Tint.fill)) }
        }
    }
}
