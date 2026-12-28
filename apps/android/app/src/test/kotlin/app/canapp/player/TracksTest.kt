package app.canapp.player

import app.canapp.api.Playing
import app.canapp.api.Purpose
import app.canapp.api.Quality
import app.canapp.api.Track
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TracksTest {
    private fun track(index: Int, language: String, market: String? = null, purpose: Purpose = Purpose.Everything) =
        Track(index = index, language = language, market = market, purpose = purpose)

    private fun playing(vararg subtitles: Track, suggested: Int) =
        Playing(
            address = "/a",
            audio = emptyList(),
            from = 0.0,
            id = "1",
            qualities = listOf(Quality.Hd),
            quality = Quality.Hd,
            subtitles = subtitles.toList(),
            subtitlesSuggested = suggested,
            version = 1,
            versions = listOf(1),
        )

    @Test
    fun `reads what was chosen in the version before`() {
        val now =
            playing(
                track(4, "en"),
                track(5, "fr", "ca"),
                track(6, "fr", "fr"),
                track(7, "fr", purpose = Purpose.Hearing),
                suggested = 4,
            )
        assertEquals(4, now.subtitlesFor(Wish.Suggested))
        assertNull(now.subtitlesFor(Wish.Off))
        assertEquals(6, now.subtitlesFor(Wish.Like(track(1, "fr", "fr"))))
        assertEquals("of another country rather than nothing", 5, now.subtitlesFor(Wish.Like(track(1, "fr", "ch"))))
        assertNull(now.subtitlesFor(Wish.Like(track(1, "de"))))
    }
}
