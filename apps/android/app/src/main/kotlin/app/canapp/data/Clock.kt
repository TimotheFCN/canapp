package app.canapp.data

import java.util.Date
import kotlin.math.abs

/** The time, for everything that is compared with a TV guide. */
object Clock {
    /** How far this device's clock is behind the server's, in seconds. */
    @Volatile private var behind = 0.0

    /**
     * Each answer of the server says what time it is there, to the second. Only a clock that is really wrong is
     * corrected.
     */
    fun serverSays(date: Date) {
        val difference = date.time / 1000 + 0.5 - System.currentTimeMillis() / 1000.0
        behind = if (abs(difference) > 3) difference else 0.0
    }

    /** Now, in Unix seconds. */
    fun present(): Double = System.currentTimeMillis() / 1000.0 + behind
}
