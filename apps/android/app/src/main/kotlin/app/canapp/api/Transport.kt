package app.canapp.api

import java.io.IOException
import java.net.URLEncoder
import kotlinx.serialization.json.Json

/** The server said no: with which status, and perhaps why. */
class Refused(val status: Int, val body: String = "", val retryAfter: Int? = null) :
    IOException("the server answered $status")

val json = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
}

/** How the addresses of [Api] are asked. */
abstract class Transport {
    /** Any thread but the main one runs [read]. */
    abstract suspend fun <T> exchange(
        method: String,
        path: String,
        query: List<Pair<String, Any?>>,
        body: String?,
        read: (status: Int, text: String) -> T,
    ): T

    protected suspend inline fun <reified T> ask(
        method: String,
        path: String,
        query: List<Pair<String, Any?>> = emptyList(),
        body: String? = null,
    ): T = exchange(method, path, query, body) { _, text -> json.decodeFromString(text) }

    protected suspend fun status(
        method: String,
        path: String,
        query: List<Pair<String, Any?>> = emptyList(),
        body: String? = null,
    ): Int = exchange(method, path, query, body) { status, _ -> status }

    protected suspend fun send(
        method: String,
        path: String,
        query: List<Pair<String, Any?>> = emptyList(),
        body: String? = null,
    ) = exchange(method, path, query, body) { _, _ -> }

    protected inline fun <reified T> encode(body: T): String = json.encodeToString(body)

    protected fun segment(value: Any): String = URLEncoder.encode("$value", "UTF-8").replace("+", "%20")
}
