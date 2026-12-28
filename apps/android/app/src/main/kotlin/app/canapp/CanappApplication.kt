package app.canapp

import android.app.Application
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.canapp.data.Cache
import app.canapp.data.Queries
import app.canapp.data.Server
import app.canapp.data.Settings
import app.canapp.data.SignedIn
import app.canapp.player.Habits
import coil3.ImageLoader
import coil3.disk.DiskCache
import coil3.disk.directory
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.crossfade
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient

class CanappApplication : Application() {
    val canapp by lazy { Canapp(this) }
}

/** What lives as long as the app does. */
class Canapp(private val context: Context) {
    val tv = context.packageManager.hasSystemFeature(PackageManager.FEATURE_LEANBACK)
    val settings = Settings(context)
    private val cookies = SignedIn(settings)
    /** Of whoever watches on this device. */
    val habits = Habits(settings.player)

    val http: OkHttpClient =
        OkHttpClient.Builder()
            .cookieJar(cookies)
            .connectTimeout(8, TimeUnit.SECONDS)
            // The server tries several sources before it says that nothing plays.
            .readTimeout(40, TimeUnit.SECONDS)
            .build()

    val images: ImageLoader by lazy {
        val client = http.newBuilder().dispatcher(okhttp3.Dispatcher().apply { maxRequestsPerHost = 12 }).build()
        ImageLoader.Builder(context)
            .components { add(OkHttpNetworkFetcherFactory(callFactory = { client })) }
            .memoryCache { MemoryCache.Builder().maxSizePercent(context, 0.2).build() }
            .diskCache {
                DiskCache.Builder().directory(context.cacheDir.resolve("pictures")).maxSizeBytes(150L shl 20).build()
            }
            .crossfade(160)
            .build()
    }

    /** One server, and what it said. */
    class Connection(val server: Server) {
        val scope: CoroutineScope = MainScope()
        val cache = Cache(server, scope)

        init {
            server.onRefused = {
                when (it) {
                    401 -> cache.changed(Queries.door.key)
                    423 -> cache.changed(Queries.profiles.key)
                }
            }
        }
    }

    var connection by mutableStateOf(settings.address?.toHttpUrlOrNull()?.let { Connection(server(it)) })
        private set

    private fun server(address: HttpUrl): Server {
        val system = if (tv) "Android TV" else "Android"
        // Headers are plain ASCII, names of devices are not always.
        val model = Build.MODEL.filter { it in ' '..'~' }
        return Server(address, http, "Canapp/${BuildConfig.VERSION_NAME} ($system; $model)")
    }

    /** False when no Canapp server answers there. */
    suspend fun connect(typed: String): Boolean {
        val server = Server.find(typed, ::server) ?: return false
        settings.address = "${server.address}"
        connection = Connection(server)
        return true
    }

    fun disconnect() {
        connection?.scope?.cancel()
        connection = null
        cookies.forget()
        settings.address = null
        settings.profile = null
    }
}
