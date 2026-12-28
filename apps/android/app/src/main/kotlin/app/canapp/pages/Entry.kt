package app.canapp.pages

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.canapp.R
import app.canapp.api.Refused
import app.canapp.api.SignIn as Login
import app.canapp.app.LocalCanapp
import app.canapp.data.LocalCache
import app.canapp.data.LocalWords
import app.canapp.data.Words
import app.canapp.ui.Button
import app.canapp.ui.Field
import app.canapp.ui.LocalServer
import app.canapp.ui.LocalShape
import app.canapp.ui.Text
import app.canapp.ui.Tint
import app.canapp.ui.Type
import app.canapp.ui.Typed
import app.canapp.ui.place
import java.io.IOException
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Why a password was not accepted, in words. */
fun refusal(e: IOException, wrong: String, t: Words): String =
    when ((e as? Refused)?.status) {
        403 -> wrong
        422 -> t(R.string.too_short)
        429 -> t(R.string.wait_for, e.retryAfter ?: 5)
        else -> "${t(R.string.wrong)}. ${t(R.string.wrong_hint)}"
    }

/** What comes before the pages: the question on the left of a television, its answer on the right. */
@Composable
fun EntryLayout(title: String, hint: String? = null, content: @Composable ColumnScope.() -> Unit) {
    val tv = LocalShape.current.tv

    @Composable
    fun Question(modifier: Modifier) =
        Column(modifier) {
            Image(painterResource(R.drawable.sofa), null, Modifier.size(56.dp, 34.dp))
            Spacer(Modifier.height(22.dp))
            Text(title, style = Type.page)
            if (hint != null) Text(hint, Modifier.padding(top = 10.dp), color = Tint.quiet)
        }

    if (tv)
        Row(
            Modifier.fillMaxSize().padding(horizontal = 96.dp),
            Arrangement.spacedBy(72.dp),
            Alignment.CenterVertically,
        ) {
            Question(Modifier.weight(1f))
            Column(Modifier.width(400.dp).verticalScroll(rememberScrollState()).padding(vertical = 40.dp)) { content() }
        }
    else
        Box(Modifier.fillMaxSize().systemBarsPadding().imePadding(), Alignment.TopCenter) {
            Column(Modifier.widthIn(max = 460.dp).verticalScroll(rememberScrollState()).padding(24.dp, 48.dp)) {
                Question(Modifier.fillMaxWidth())
                Spacer(Modifier.height(32.dp))
                content()
            }
        }
}

@Composable
fun Problem(text: String?) {
    if (text != null) Text(text, Modifier.padding(top = 12.dp), color = Tint.alert)
}

/** Which server this device watches. */
@Composable
fun FindServer(connect: suspend (String) -> Boolean) {
    val t = LocalWords.current
    val scope = rememberCoroutineScope()
    var address by rememberSaveable { mutableStateOf("") }
    var asking by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val go: () -> Unit = {
        if (address.isNotBlank() && !asking)
            scope.launch {
                asking = true
                problem = null
                if (!connect(address)) problem = t(R.string.no_server)
                asking = false
            }
    }
    EntryLayout(t(R.string.welcome)) {
        Field(
            address,
            { address = it },
            Typed.Address,
            Modifier.place("address", first = true),
            t(R.string.address),
            t(R.string.address_example),
            done = go,
        )
        Problem(problem)
        Spacer(Modifier.height(20.dp))
        Button(t(R.string.continue_setup), go, Modifier.place("go"), main = true, enabled = !asking)
    }
}

/** [new]: nobody has an account on this server yet. */
@Composable
fun SignIn(new: Boolean) {
    val t = LocalWords.current
    val canapp = LocalCanapp.current
    var byCode by rememberSaveable { mutableStateOf(canapp.tv && !new) }
    if (byCode) ByCode { byCode = false }
    else
        EntryLayout(t(if (new) R.string.welcome else R.string.sign_in), if (new) t(R.string.setup_hint) else null) {
            Enter(new) { byCode = true }
        }
}

@Composable
private fun Enter(new: Boolean, useCode: () -> Unit) {
    val t = LocalWords.current
    val server = LocalServer.current
    val cache = LocalCache.current
    val canapp = LocalCanapp.current
    val scope = rememberCoroutineScope()
    var name by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var asking by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    val enter: () -> Unit = {
        if (name.isNotBlank() && password.isNotEmpty() && !asking)
            scope.launch {
                asking = true
                problem = null
                try {
                    server.enter(Login(name.trim(), password))
                    cache.doorChanged()
                } catch (e: IOException) {
                    problem = refusal(e, t(R.string.wrong_password), t)
                }
                asking = false
            }
    }
    Field(name, { name = it }, Typed.Name, Modifier.place("name", true), t(R.string.username), last = false)
    Spacer(Modifier.height(16.dp))
    val hint = if (new) t(R.string.password_hint) else null
    Field(
        password,
        { password = it },
        Typed.Password,
        Modifier.place("password"),
        t(R.string.password),
        hint,
        done = enter,
    )
    Problem(problem)
    Spacer(Modifier.height(20.dp))
    val button = t(if (new) R.string.create_mine else R.string.sign_in)
    Button(button, enter, Modifier.place("enter"), main = true, enabled = !asking)
    Spacer(Modifier.height(28.dp))
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        if (!new) Button(t(R.string.with_code), useCode, Modifier.place("with code"), R.drawable.ic_monitor_smartphone)
        Button(t(R.string.change_server), canapp::disconnect, Modifier.place("server"))
    }
}

private const val ASK_EVERY = 2000L

/** Shows a code until someone types it on a device that is already in. */
@Composable
private fun ByCode(usePassword: () -> Unit) {
    val t = LocalWords.current
    val server = LocalServer.current
    val cache = LocalCache.current
    val canapp = LocalCanapp.current
    var code by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) {
        var secret: String? = null
        while (true) {
            try {
                if (secret == null) {
                    val asked = server.askCode()
                    code = asked.code
                    secret = asked.secret
                } else if (server.collectCode(secret) == 204) return@LaunchedEffect cache.doorChanged()
            } catch (e: IOException) {
                // Too old: show another. Otherwise the server does not answer: ask again.
                if ((e as? Refused)?.status == 404) {
                    secret = null
                    continue
                }
            }
            delay(ASK_EVERY)
        }
    }
    EntryLayout(t(R.string.sign_in)) {
        val large = Type.title.copy(fontSize = 60.sp, lineHeight = 68.sp, fontFeatureSettings = "tnum")
        Text(code?.let { "${it.take(3)} ${it.drop(3)}" } ?: " ", style = large)
        Spacer(Modifier.height(22.dp))
        for ((i, step) in listOf(R.string.code_step_1, R.string.code_step_2, R.string.code_step_3).withIndex()) Row(
            Modifier.padding(bottom = 10.dp),
        ) {
            Text("${i + 1}.", Modifier.width(24.dp), color = Tint.quiet)
            Text(t(step), color = Tint.quiet)
        }
        Spacer(Modifier.height(20.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button(
                t(R.string.with_password),
                usePassword,
                Modifier.place("with password", first = true),
                R.drawable.ic_key_round,
            )
            Button(t(R.string.change_server), canapp::disconnect, Modifier.place("server"))
        }
    }
}
