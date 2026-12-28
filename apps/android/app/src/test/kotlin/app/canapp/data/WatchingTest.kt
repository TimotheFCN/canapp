package app.canapp.data

import app.canapp.api.EpisodeCard
import app.canapp.api.Programme
import app.canapp.api.Watch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class WatchingTest {
    private val extra = EpisodeCard(season = 0, number = 1)
    private val first = EpisodeCard(season = 1, number = 1)
    private val second = EpisodeCard(season = 1, number = 2)
    private val third = EpisodeCard(season = 2, number = 1)
    private val all = listOf(extra, first, second, third)

    private fun seen(of: EpisodeCard, position: Int) =
        Watch(duration = 1000, number = of.number, position = position, season = of.season)

    @Test
    fun `a series starts with its first episode, not with its extras`() {
        assertEquals(UpNext(first, 0), upNext(all, emptyList()))
        assertNull(upNext(emptyList(), emptyList()))
    }

    @Test
    fun `an episode is taken up where it was left`() {
        assertEquals(UpNext(second, 400), upNext(all, listOf(seen(first, 1000), seen(second, 400))))
    }

    @Test
    fun `after an episode comes the next one, also of another season`() {
        assertEquals(UpNext(third, 0), upNext(all, listOf(seen(second, 950))))
    }

    @Test
    fun `after its end a series starts again`() {
        assertEquals(UpNext(first, 0), upNext(all, listOf(seen(third, 1000))))
    }

    @Test
    fun `the credits do not count as something left to watch`() {
        assertTrue(seen(first, 940).finished)
        assertFalse(seen(first, 900).finished)
        assertFalse(Watch(duration = 0, number = 1, position = 0, season = 1).finished)
    }

    @Test
    fun `extras come after the seasons`() {
        assertEquals(listOf(1, 2, 0), seasonsOf(all))
    }

    @Test
    fun `a programme can be seen again as long as its channel keeps its beginning`() {
        val day = 86_400L
        val programme = Programme(guide = "one", start = 10 * day, stop = 10 * day + 3600, title = "News")
        assertTrue(programme.kept(2, now = 11.0 * day))
        assertFalse(programme.kept(2, now = 12.0 * day))
        assertFalse(programme.kept(2, now = 9.0 * day))
        assertEquals(When.On, programme.at(10.0 * day))
        assertEquals(When.Over, programme.at(10.0 * day + 3600))
    }
}
