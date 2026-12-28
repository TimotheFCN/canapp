package app.canapp.player

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PaceTest {
    private fun rates(times: Sequence<Double>) = Pace().let { pace -> times.mapNotNull { pace.next(it.toLong()) } }

    private fun every(length: Double, from: Double = 0.0) = generateSequence(from) { it + length }

    @Test
    fun `finds the rate of films and channels, once`() {
        assertEquals(listOf(23.976f), rates(every(1_001_000 / 24.0).take(200)).toList())
        assertEquals(listOf(24f), rates(every(1_000_000 / 24.0).take(200)).toList())
        assertEquals(listOf(50f), rates(every(20_000.0).take(200)).toList())
    }

    @Test
    fun `a jump does not disturb it`() {
        val times = every(40_000.0).take(30) + every(40_000.0, from = 60_000_000.0).take(100)
        assertEquals(listOf(25f), rates(times).toList())
    }

    @Test
    fun `an unusual rate is left alone`() {
        assertNull(rates(every(1_000_000 / 15.0).take(200)).firstOrNull())
    }
}
