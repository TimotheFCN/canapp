package app.canapp.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicSecureTextField
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldDecorator
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.drop

/** What kind of text a field expects, for the keyboard. */
enum class Typed(val type: KeyboardType, val capitals: KeyboardCapitalization = KeyboardCapitalization.None) {
    Name(KeyboardType.Text, KeyboardCapitalization.Words),
    Password(KeyboardType.Password),
    Address(KeyboardType.Uri),
    Search(KeyboardType.Text),
    Pin(KeyboardType.NumberPassword),
}

/** With a remote, the keyboard only comes when the field is pressed: it hides half of the screen. */
@Composable
fun Field(
    value: String,
    change: (String) -> Unit,
    typed: Typed,
    modifier: Modifier = Modifier,
    label: String? = null,
    hint: String? = null,
    icon: Int? = null,
    last: Boolean = true,
    done: () -> Unit = {},
) {
    var focused by remember { mutableStateOf(false) }
    var typing by remember { mutableStateOf(false) }
    val tv = LocalShape.current.tv
    val manager = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    Column(Modifier.fillMaxWidth()) {
        if (label != null) {
            Text(label, style = Type.small, color = Tint.quiet)
            Spacer(Modifier.height(6.dp))
        }
        val state = rememberTextFieldState(value)
        val tell by rememberUpdatedState(change)
        LaunchedEffect(state) { snapshotFlow { "${state.text}" }.drop(1).collect { tell(it) } }
        // Chosen by other means than typing, or not accepted as typed.
        LaunchedEffect(value) { if (value != "${state.text}") state.setTextAndPlaceCursorAtEnd(value) }
        val field =
            modifier
                .fillMaxWidth()
                .semantics { (label ?: hint)?.let { contentDescription = it } }
                .onFocusChanged {
                    focused = it.isFocused
                    if (!focused) typing = false
                }
                .onPreviewKeyEvent {
                    // A field takes the arrows of remotes that are not a device of their own, as over HDMI.
                    val act: () -> Unit =
                        when (it.key) {
                            Key.DirectionDown -> { ->
                                manager.moveFocus(FocusDirection.Down)
                            }
                            Key.DirectionUp -> { ->
                                manager.moveFocus(FocusDirection.Up)
                            }
                            Key.DirectionCenter -> { ->
                                typing = true
                                // Closed since, and still waited for by the field.
                                keyboard?.show()
                            }
                            else -> return@onPreviewKeyEvent false
                        }
                    if (it.type == KeyEventType.KeyDown) act()
                    true
                }
        val style = Type.body.copy(color = Tint.text)
        val options =
            KeyboardOptions(
                typed.capitals,
                autoCorrectEnabled = false,
                typed.type,
                when {
                    typed == Typed.Search -> ImeAction.Search
                    last -> ImeAction.Done
                    else -> ImeAction.Next
                },
                // Until then, the field does not listen to a keyboard, and showing one does nothing.
                showKeyboardOnFocus = !tv || typing,
            )
        val act = KeyboardActionHandler { usual ->
            usual()
            if (last) done()
        }
        val cursor = SolidColor(Tint.lamp)
        val around = TextFieldDecorator { text ->
            Row(
                Modifier.height(if (tv) 46.dp else 52.dp)
                    .clip(Round.button)
                    .background(if (focused) Tint.fillMore else Tint.fill)
                    .border(2.dp, if (focused) Tint.lamp else Color.Transparent, Round.button)
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (icon != null) Icon(icon, Modifier.padding(end = 12.dp), color = Tint.quiet)
                Box(Modifier.weight(1f)) {
                    if (state.text.isEmpty() && hint != null) Text(hint, color = Tint.quiet, lines = 1)
                    text()
                }
            }
        }
        if (typed == Typed.Password)
            BasicSecureTextField(
                state,
                field,
                textStyle = style,
                keyboardOptions = options,
                onKeyboardAction = act,
                cursorBrush = cursor,
                decorator = around,
            )
        else
            BasicTextField(
                state,
                field,
                textStyle = style,
                keyboardOptions = options,
                onKeyboardAction = act,
                lineLimits = TextFieldLineLimits.SingleLine,
                cursorBrush = cursor,
                decorator = around,
            )
    }
}
