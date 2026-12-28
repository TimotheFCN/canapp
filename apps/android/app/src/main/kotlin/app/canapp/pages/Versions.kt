package app.canapp.pages

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Hdr
import app.canapp.api.Quality
import app.canapp.api.Title
import app.canapp.api.Version
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.data.LocalWords
import app.canapp.data.Words
import app.canapp.ui.Choice
import app.canapp.ui.Choices
import app.canapp.ui.Line
import app.canapp.ui.Sheet
import app.canapp.ui.place

private val HDR = mapOf(Hdr.DolbyVision to "Dolby Vision", Hdr.Hdr10Plus to "HDR10+", Hdr.Hdr10 to "HDR10")
private val CODECS =
    mapOf(
        "h264" to "H.264",
        "hevc" to "HEVC",
        "av1" to "AV1",
        "vp9" to "VP9",
        "mpeg4" to "MPEG-4",
        "mpeg2video" to "MPEG-2",
    )

private fun channels(n: Int, t: Words) = if (n > 2) "${n - 1}.1" else t(R.string.stereo)

/** Those that were not found to be something else. */
private fun sureOf(versions: List<Version>) = versions.filter { it.doubt == null }.ifEmpty { versions }

/** The best picture and sound there is, in the language of the person if possible. */
fun marksOf(versions: List<Version>, home: String, t: Words): List<String> {
    val known = sureOf(versions).filter { it.quality != null }
    val mine = known.filter { it.market == home || it.multiAudio }.ifEmpty { known }
    val quality = mine.maxOfOrNull { it.quality!! } ?: return emptyList()
    val best = mine.filter { it.quality == quality }
    val sound = best.maxOf { it.audioChannels ?: 0 }
    return listOfNotNull(
        t.quality(quality),
        best.mapNotNull { it.hdr }.maxOrNull()?.let(HDR::get),
        if (sound > 0) channels(sound, t) else null,
    )
}

/** What a person hears in it, in one word. */
private fun heardIn(v: Version, home: String, t: Words): String =
    when {
        v.languages.isNotEmpty() -> t.spoken(if (t.language in v.languages) t.language else v.languages.first())
        v.multiAudio -> t.tongue(home)
        v.subtitled && v.market == home -> t(R.string.original)
        else -> v.market?.let(t::tongue) ?: t(R.string.other_version)
    }

/** For who asks what is behind a name. */
private fun inDetail(v: Version, alone: Boolean, t: Words) =
    listOfNotNull(
            v.hdr?.let(HDR::get),
            t(R.string.several_languages).takeIf { v.multiAudio || v.languages.size > 1 },
            v.audioChannels?.let { channels(it, t) },
            v.videoCodec?.let { CODECS[it] ?: it.uppercase() },
            v.kbps?.let(t::rate),
            v.source.takeIf { !alone },
        )
        .joinToString(", ")

/**
 * Two questions that anyone can answer: which language, then which quality. A film often has several files for the same
 * answer: the best one stands for them, and the others are there for when it does not work.
 */
@Composable
fun Versions(title: Title, versions: List<Version>, at: Int?, close: () -> Unit) {
    val t = LocalWords.current
    val navigator = LocalNavigator.current
    val home = LocalSession.current.profile.market
    val alone = remember(versions) { versions.distinctBy { it.source }.size == 1 }
    val heard = remember(versions) { sureOf(versions).groupBy { heardIn(it, home, t) } }
    val languages =
        remember(heard) {
            heard.keys.sortedBy { if (it == t.tongue(home)) 0 else if (it == t(R.string.original)) 1 else 2 }
        }
    var language by remember { mutableStateOf(languages.first()) }
    var open by remember(language) { mutableStateOf<Quality?>(null) }
    var all by remember(language) { mutableStateOf(false) }
    val qualities = heard[language].orEmpty().groupBy { it.quality }
    Sheet(t(R.string.language_and_quality), close) {
        if (languages.size > 1) {
            Choices(
                languages.map { Choice(it, it) },
                language,
                { language = it },
                name = "language",
                edge = PaddingValues(horizontal = 28.dp),
            )
            Spacer(Modifier.height(12.dp))
        }
        LazyColumn(
            contentPadding = PaddingValues(12.dp, 0.dp, 12.dp, 24.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            for ((quality, same) in qualities) {
                val name =
                    when {
                        quality != null -> t.quality(quality)
                        qualities.size > 1 -> t(R.string.other_version)
                        else -> t(R.string.watch)
                    }
                val opened = all && open == quality
                for ((i, version) in (if (opened) same else same.take(1)).withIndex()) item("${version.id}") {
                    Line(
                        if (i > 0) "$name, ${t(R.string.nth_version, i + 1)}" else name,
                        {
                            close()
                            navigator.open(Route.Watch(title, at = at?.toLong(), version = version.id))
                        },
                        Modifier.place("${version.id}", first = i == 0 && quality == qualities.keys.first()),
                        inDetail(version, alone, t),
                    )
                }
                if (same.size > 1 && !opened)
                    item("others $quality") {
                        val others = same.size - 1
                        Line(
                            t.plural(R.plurals.others, others, others),
                            {
                                open = quality
                                all = true
                            },
                            Modifier.place("others $quality"),
                            icon = R.drawable.ic_chevron_down,
                        )
                    }
            }
        }
    }
}
