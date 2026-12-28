package app.canapp.player

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Playing
import app.canapp.api.Quality
import app.canapp.api.Track
import app.canapp.data.LocalWords
import app.canapp.data.Words
import app.canapp.ui.Choice
import app.canapp.ui.Line
import app.canapp.ui.Options
import app.canapp.ui.Pressable
import app.canapp.ui.Sheet
import app.canapp.ui.Text
import app.canapp.ui.Type
import app.canapp.ui.place

/**
 * The language, and what sets a track apart from the others: "Français", "Canada, audiodescription". What the file
 * calls it is only shown if its language is unknown.
 */
fun named(tracks: List<Track>, t: Words): List<Choice<Int?>> {
    // The person's language first, the others in the order of the file.
    val languages = listOf(t.language) + tracks.map { it.language }
    val names =
        tracks.sortedWith(compareBy({ languages.indexOf(it.language) }, { it.purpose })).mapIndexed { i, track ->
            val language = track.language ?: return@mapIndexed Triple(track, track.name ?: t(R.string.track, i + 1), "")
            val markets = tracks.filter { it.language == language }.mapNotNull { it.market }.distinct()
            val market = track.market?.takeIf { markets.size > 1 }?.let(t::market)
            val more = listOfNotNull(market, t.purpose(track.purpose)).filter { it.isNotEmpty() }
            Triple(track, t.spoken(language), more.joinToString(", "))
        }
    return names.mapIndexed { i, (track, text, more) ->
        val before = names.take(i).count { it.second == text && it.third == more }
        val name = if (before > 0) "$text ${before + 1}" else text
        Choice(track.index, name, more.replaceFirstChar { it.titlecase() }.ifEmpty { null })
    }
}

/** What a person wants to read, in this title and the next ones. */
sealed interface Wish {
    /** What the server suggests. */
    data object Suggested : Wish

    data object Off : Wish

    data class Like(val track: Track) : Wish
}

/** The track most like the one a person chose, perhaps in another version. */
fun Playing.subtitlesFor(wish: Wish): Int? =
    when (wish) {
        Wish.Suggested -> subtitlesSuggested
        Wish.Off -> null
        is Wish.Like -> {
            val same = subtitles.filter { it.language == wish.track.language && it.purpose == wish.track.purpose }
            (same.find { it.market == wish.track.market } ?: same.firstOrNull())?.index
        }
    }

/** Whether there is anything to choose among the tracks. */
val Playing.hasTracks
    get() = audio.size > 1 || subtitles.isNotEmpty()

/** What the menu of the tracks is about. */
fun Playing.tracksName() =
    when {
        subtitles.isEmpty() -> R.string.sound
        audio.size > 1 -> R.string.sound_and_subtitles
        else -> R.string.subtitles
    }

/** A film has its versions on its page. */
fun Playback.hasOther(playing: Playing) = channel && playing.versions.size > 1

@Composable
fun QualityMenu(playback: Playback, playing: Playing, close: () -> Unit) {
    val t = LocalWords.current
    val mine = playback.quality?.takeIf { it in playing.qualities }
    val automatic = Choice<Quality?>(null, t(R.string.automatic), t.quality(playing.quality).takeIf { mine == null })
    Sheet(t(R.string.quality), close) { leave ->
        Options(listOf(automatic) + playing.qualities.map { Choice(it, t.quality(it)) }, mine) {
            playback.chooseQuality(it)
            leave()
        }
        // The way out when a source shows something else than the programme.
        if (playback.hasOther(playing))
            Line(
                t(R.string.other_version),
                {
                    playback.chooseOther()
                    leave()
                },
                Modifier.padding(12.dp, 0.dp, 12.dp, 24.dp).place("other"),
                value = "${playing.versions.indexOf(playing.version) + 1}/${playing.versions.size}",
            )
    }
}

@Composable
fun SoundMenu(playback: Playback, playing: Playing, wish: Wish, choose: (Wish) -> Unit, close: () -> Unit) {
    val t = LocalWords.current
    val sounds = remember(playing) { named(playing.audio, t) }
    val subtitles = remember(playing) { listOf(Choice<Int?>(null, t(R.string.off))) + named(playing.subtitles, t) }
    val sound = playing.audioPlaying
    val subtitle = playing.subtitlesFor(wish)
    val both = sounds.size > 1 && playing.subtitles.isNotEmpty()
    var onSound by remember { mutableStateOf(sounds.size > 1) }
    Sheet(t(playing.tracksName()), close) { leave ->
        if (both)
            Row(Modifier.padding(16.dp, 0.dp, 16.dp, 12.dp), Arrangement.spacedBy(8.dp)) {
                val tabs =
                    listOf(
                        Triple(true, R.string.sound, sounds.find { it.id == sound }),
                        Triple(false, R.string.subtitles, subtitles.find { it.id == subtitle }),
                    )
                for ((which, name, now) in tabs) Pressable(
                    { onSound = which },
                    Modifier.weight(1f).place("tab $which"),
                    chosen = onSound == which,
                    padding = PaddingValues(14.dp, 8.dp),
                ) { surface ->
                    Column(Modifier.fillMaxWidth()) {
                        Text(t(name), style = Type.small, color = surface.quiet, lines = 1)
                        Text(now?.text ?: "", style = Type.button, color = surface.text, lines = 1)
                    }
                }
            }
        key(onSound) {
            if (onSound)
                Options(sounds, sound) {
                    if (it != null) playback.chooseSound(it)
                    leave()
                }
            else
                Options(subtitles, subtitle) { index ->
                    choose(playing.subtitles.find { it.index == index }?.let(Wish::Like) ?: Wish.Off)
                    leave()
                }
        }
    }
}
