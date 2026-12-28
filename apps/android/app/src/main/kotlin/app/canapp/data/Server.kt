package app.canapp.data

import app.canapp.api.Api
import app.canapp.api.Refused
import java.io.IOException
import java.net.URLEncoder
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runInterruptible
import kotlinx.serialization.SerializationException
import okhttp3.Cookie
import okhttp3.CookieJar
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody

/** One Canapp server, on which [http] is signed in. [agent]: what it calls this device. */
class Server(val address: HttpUrl, private val http: OkHttpClient, private val agent: String) : Api() {
    /** Told the status of each refusal, whoever asked. */
    var onRefused: (Int) -> Unit = {}

    override suspend fun <T> exchange(
        method: String,
        path: String,
        query: List<Pair<String, Any?>>,
        body: String?,
        read: (Int, String) -> T,
    ): T {
        val url = address.resolve(path)!!.newBuilder()
        for ((name, value) in query) if (value != null) url.addQueryParameter(name, "$value")
        val content = if (method == "GET") null else body.orEmpty().toRequestBody(if (body != null) JSON else null)
        val request = Request.Builder().url(url.build()).header("user-agent", agent).method(method, content).build()
        try {
            return runInterruptible(Dispatchers.IO) {
                http.newCall(request).execute().use { answer ->
                    answer.headers.getDate("date")?.let(Clock::serverSays)
                    val text = answer.body.string()
                    if (!answer.isSuccessful)
                        throw Refused(answer.code, text, answer.header("retry-after")?.toIntOrNull())
                    read(answer.code, text)
                }
            }
        } catch (e: Refused) {
            onRefused(e.status)
            throw e
        } catch (e: SerializationException) {
            // Not a Canapp server, or one of another age.
            throw IOException(e)
        }
    }

    /** Of a file next to the server's pages, or already complete. */
    fun url(path: String): String = address.resolve(path)?.toString() ?: path

    /** The picture of a channel, which only the server can reach. */
    fun logo(id: String, profile: Long): String =
        url("/api/picture?profile=$profile&id=${URLEncoder.encode(id, "UTF-8")}")

    companion object {
        private val JSON = "application/json".toMediaType()
        private const val PORT = 8100

        /** What someone may mean by what they typed, the most likely first. */
        fun candidates(typed: String): List<HttpUrl> {
            val text = typed.trim().trimEnd('/')
            if ("://" in typed) return listOfNotNull(text.toHttpUrlOrNull())
            val named = Regex(":\\d+$").containsMatchIn(text)
            val open = if (named) listOf("http://$text") else listOf("http://$text:$PORT", "http://$text")
            // A bare number or name is a machine at home, which rarely has a certificate.
            val host = text.substringBefore(':')
            val home = '.' !in host || host.all { it.isDigit() || it == '.' } || host.endsWith(".local")
            val all = if (home) open + "https://$text" else listOf("https://$text") + open
            return all.mapNotNull { it.toHttpUrlOrNull() }
        }

        /** The first of [candidates] where a Canapp server answers. */
        suspend fun find(typed: String, connect: (HttpUrl) -> Server): Server? {
            for (address in candidates(typed)) {
                val server = connect(address)
                try {
                    server.door()
                    return server
                } catch (e: CancellationException) {
                    throw e
                } catch (_: IOException) {
                    // Another one may.
                }
            }
            return null
        }
    }
}

/** Keeps the one cookie that signs this device in. */
class SignedIn(private val settings: Settings) : CookieJar {
    @Volatile
    private var kept =
        settings.address?.toHttpUrlOrNull()?.let { url -> settings.cookie?.let { Cookie.parse(url, it) } }

    override fun loadForRequest(url: HttpUrl) = listOfNotNull(kept?.takeIf { it.matches(url) })

    override fun saveFromResponse(url: HttpUrl, cookies: List<Cookie>) {
        val new = cookies.find { it.name == "canapp" } ?: return
        kept = new
        settings.cookie = new.toString()
    }

    fun forget() {
        kept = null
        settings.cookie = null
    }
}
