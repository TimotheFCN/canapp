package app.canapp.player

import app.canapp.api.Quality.Fhd
import app.canapp.api.Quality.Hd
import app.canapp.api.Quality.Sd
import app.canapp.api.Quality.Uhd
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlin.time.TestTimeSource
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SlownessTest {
    private val time = TestTimeSource()
    private var ahead = 3.seconds
    private var told = 0
    private val slowness = Slowness(time, { ahead }) { told++ }

    @Test
    fun `parts that take longer to come than to watch are too slow`() {
        repeat(2) { slowness.received(length = 4.seconds, took = 5.seconds) }
        assertEquals(0, told)
        slowness.received(length = 4.seconds, took = 5.seconds)
        assertEquals(1, told)
        repeat(5) { slowness.received(length = 4.seconds, took = 5.seconds) }
        assertEquals("only once", 1, told)
    }

    @Test
    fun `one slow part among others is not`() {
        repeat(5) {
            repeat(2) { slowness.received(length = 4.seconds, took = 5.seconds) }
            slowness.received(length = 4.seconds, took = 1.seconds)
        }
        assertEquals(0, told)
    }

    @Test
    fun `nothing is too slow while enough is ready`() {
        ahead = 30.seconds
        repeat(5) { slowness.received(length = 4.seconds, took = 5.seconds) }
        slowness.asked(4.seconds)
        repeat(60) { slowness.tick() }
        assertEquals(0, told)
    }

    @Test
    fun `a part that does not come at all is too slow`() {
        slowness.asked(2.seconds)
        repeat(6) { slowness.tick() }
        assertEquals(0, told)
        slowness.tick()
        assertEquals(1, told)
    }

    @Test
    fun `a picture that keeps stopping is too slow, unless someone jumped`() {
        time += 1.minutes
        repeat(3) {
            slowness.jumped()
            time += 1.seconds
            slowness.stopped()
        }
        assertEquals(0, told)
        repeat(3) {
            time += 20.seconds
            slowness.stopped()
        }
        assertEquals(1, told)
    }

    @Test
    fun `stops that are far apart are not`() {
        repeat(6) {
            time += 70.seconds
            slowness.stopped()
        }
        assertEquals(0, told)
    }

    @Test
    fun `goes down one step at a time, and not below HD`() {
        val all = listOf(Uhd, Fhd, Hd, Sd)
        assertEquals(listOf(Fhd, Hd, null), listOf(Uhd, Fhd, Hd).map { below(it, all) })
        assertEquals(Hd, below(Uhd, listOf(Uhd, Hd)))
        assertNull(below(Sd, all))
    }

    @Test
    fun `the lowest of several limits counts`() {
        assertEquals(Hd, lowest(Hd, null, Uhd))
        assertNull(lowest(null, null))
    }
}
