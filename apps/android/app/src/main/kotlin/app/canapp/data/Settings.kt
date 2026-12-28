package app.canapp.data

import android.content.Context
import androidx.core.content.edit
import java.util.UUID

/** What this device remembers by itself. The rest is on the server. */
class Settings(context: Context) {
    private val kept = context.getSharedPreferences("canapp", Context.MODE_PRIVATE)

    /** Of the server: "https://canapp.example/". */
    var address by text("address")
    /** What signs this device in. */
    var cookie by text("cookie")

    /**
     * What the server knows the player of this device by. It gives one stream to each, so changing channel works even
     * when the subscription allows only one, and so does coming back after the app was killed.
     */
    val player: String by lazy {
        kept.getString("player", null) ?: "${UUID.randomUUID()}".also { kept.edit { putString("player", it) } }
    }

    var profile: Long?
        get() = kept.getLong("profile", 0).takeIf { it > 0 }
        set(value) = kept.edit { putLong("profile", value ?: 0) }

    /** The latest searches, newest first. */
    var searches: List<String>
        get() = kept.getString("searches", null)?.split('\n').orEmpty()
        set(value) = kept.edit { putString("searches", value.joinToString("\n").ifEmpty { null }) }

    private fun text(name: String) =
        object : kotlin.properties.ReadWriteProperty<Settings, String?> {
            override fun getValue(thisRef: Settings, property: kotlin.reflect.KProperty<*>) = kept.getString(name, null)

            override fun setValue(thisRef: Settings, property: kotlin.reflect.KProperty<*>, value: String?) =
                kept.edit {
                    putString(name, value)
                }
        }
}
