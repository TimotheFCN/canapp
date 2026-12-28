package app.canapp.player

import org.junit.Assert.assertEquals
import org.junit.Test

class StreamTest {
    private fun list(target: Int, date: String) = "#EXTM3U\n#EXT-X-TARGETDURATION:$target\n$date#EXTINF:9.6,\n1.m4s\n"

    private val date = "#EXT-X-PROGRAM-DATE-TIME:2026-01-01T00:00:00.000Z\n"

    @Test
    fun `the clock of the device does not matter`() {
        assertEquals(list(10, ""), adapted(list(10, date), live = true))
    }

    @Test
    fun `the list of a film is asked for again soon, however long its parts are`() {
        assertEquals(list(2, ""), adapted(list(10, date), live = false))
    }
}
