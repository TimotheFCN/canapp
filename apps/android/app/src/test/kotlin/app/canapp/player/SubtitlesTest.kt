package app.canapp.player

import org.junit.Assert.assertEquals
import org.junit.Test

class SubtitlesTest {
    @Test
    fun `reads lines with their times`() {
        val file =
            """
            WEBVTT

            1
            00:01.500 --> 00:03.000 line:80%
            <i>Who is there?</i>
            - Me &amp; you

            01:02:03.250 --> 01:02:04.000
            &lt;knock&gt;
            """
                .trimIndent()
        val cues = listOf(Cue(1.5, 3.0, "Who is there?\n- Me & you"), Cue(3723.25, 3724.0, "<knock>"))
        assertEquals(cues, cuesOf(file))
        assertEquals(cues, cuesOf(file.replace("\n", "\r\n")))
    }

    @Test
    fun `a file that is still being written is read as far as it goes`() {
        val whole = "WEBVTT\n\n00:01.000 --> 00:02.000\nOne\n\n"
        val one = listOf(Cue(1.0, 2.0, "One"))
        assertEquals(one, cuesOf(whole + "00:03.0"))
        assertEquals(one, cuesOf(whole + "00:03.000 --> 00:04.000\n"))
        assertEquals(emptyList<Cue>(), cuesOf(""))
    }
}
