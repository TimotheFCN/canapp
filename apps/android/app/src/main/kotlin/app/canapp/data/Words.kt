package app.canapp.data

import android.content.Context
import android.content.res.Configuration
import android.icu.text.RelativeDateTimeFormatter
import android.icu.text.RelativeDateTimeFormatter.AbsoluteUnit
import android.icu.text.RelativeDateTimeFormatter.Direction
import androidx.annotation.PluralsRes
import androidx.annotation.StringRes
import androidx.compose.runtime.staticCompositionLocalOf
import app.canapp.R
import app.canapp.api.Purpose
import app.canapp.api.Quality
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

/** Texts, names and times in the language of the person who watches, which may not be that of the device. */
class Words(context: Context, language: String) {
    val language = if (language in LANGUAGES) language else "en"
    // Alone, "en" is American: 08:45 PM.
    private val locale: Locale = if (this.language == "en") Locale.UK else Locale.forLanguageTag(this.language)
    private val resources =
        context
            .createConfigurationContext(Configuration(context.resources.configuration).also { it.setLocale(locale) })
            .resources

    private val clock = DateTimeFormatter.ofPattern("HH:mm", locale)
    private val exact = DateTimeFormatter.ofPattern("HH:mm:ss", locale)
    private val date = DateTimeFormatter.ofPattern("EEE d", locale)
    private val near = RelativeDateTimeFormatter.getInstance(locale)

    operator fun invoke(@StringRes text: Int): String = resources.getString(text)

    operator fun invoke(@StringRes text: Int, vararg with: Any): String = resources.getString(text, *with)

    fun plural(@PluralsRes text: Int, count: Int, vararg with: Any): String =
        resources.getQuantityString(text, count, *with)

    /** A length: "45 min", "1 h 05". */
    fun minutes(m: Int) = if (m < 60) "$m min" else "${m / 60} h ${(m % 60).toString().padStart(2, '0')}"

    fun left(m: Int) = plural(R.plurals.left, m, minutes(m))

    fun season(n: Int) = if (n == 0) this(R.string.extras) else this(R.string.season, n)

    fun episode(n: Int) = this(R.string.episode, n)

    fun episodeShort(season: Int, n: Int) =
        if (season == 0) this(R.string.extra_short, n) else this(R.string.episode_short, season, n)

    /** "Season 1, episode 3". */
    fun place(season: Int, n: Int) = "${season(season)}, ${episode(n).lowercase(locale)}"

    fun age(a: Int) = if (a == 0) this(R.string.all_ages) else this(R.string.age, a)

    fun genre(id: String) = GENRES[id]?.let { this(it.name) } ?: id.capital()

    /** Of a row: "Action films". */
    fun genreRow(id: String, series: Boolean) =
        GENRES[id]?.let { if (series) it.series else it.films }?.let { this(it) } ?: genre(id)

    fun purpose(p: Purpose) =
        when (p) {
            Purpose.Everything -> ""
            Purpose.Forced -> this(R.string.forced)
            Purpose.Hearing -> this(R.string.hearing)
            Purpose.Described -> this(R.string.described)
            Purpose.Commentary -> this(R.string.commentary)
        }

    fun quality(q: Quality) =
        when (q) {
            Quality.Uhd -> "4K"
            Quality.Fhd -> "Full HD"
            Quality.Hd -> "HD"
            Quality.Sd -> "Standard"
        }

    fun spoken(code: String) = Locale.forLanguageTag(code).getDisplayLanguage(locale).capital()

    /** A country, or an area that is not one or not under its official code. */
    fun market(id: String) =
        when (id) {
            "uk" -> region("GB")
            "en",
            "ar" -> spoken(id)
            "latam" -> region("419")
            "af" -> this(R.string.africa)
            "other" -> this(R.string.elsewhere)
            "exyu" -> "Ex-Yu"
            else -> region(id)
        }

    /** The language of the films made for a market, or its name if there are several. */
    fun tongue(id: String) = if (id in MIXED) market(id) else spoken(TONGUES[id] ?: id)

    private fun region(code: String) = Locale.Builder().setRegion(code).build().getDisplayCountry(locale)

    fun time(seconds: Long): String = clock.format(local(seconds))

    /** "Yesterday", "Thu 24". */
    fun day(day: LocalDate): String {
        val text =
            when (ChronoUnit.DAYS.between(LocalDate.now(), day)) {
                -1L -> near.format(Direction.LAST, AbsoluteUnit.DAY)
                0L -> near.format(Direction.THIS, AbsoluteUnit.DAY)
                1L -> near.format(Direction.NEXT, AbsoluteUnit.DAY)
                else -> date.format(day)
            }
        return text.capital()
    }

    /** To the second, and with its day unless it is today: "Yesterday 20:45:12". */
    fun moment(seconds: Double): String {
        val at = local(seconds.toLong())
        val time = exact.format(at)
        return if (at.toLocalDate() == LocalDate.now()) time else "${day(at.toLocalDate())} $time"
    }

    /** Of a file: "9.9 Mbit/s". */
    fun rate(kbps: Int): String = String.format(locale, "%.1f Mbit/s", kbps / 1000.0)

    fun lower(text: String) = text.lowercase(locale)

    private fun String.capital() = replaceFirstChar { it.titlecase(locale) }

    companion object {
        val LANGUAGES = listOf("en", "fr")

        /** What is spoken in films for a market, where that is not its own code. */
        private val TONGUES =
            mapOf(
                "us" to "en",
                "uk" to "en",
                "latam" to "es",
                "br" to "pt",
                "at" to "de",
                "jp" to "ja",
                "kr" to "ko",
                "cn" to "zh",
                "al" to "sq",
                "cz" to "cs",
                "dk" to "da",
                "ee" to "et",
                "gr" to "el",
                "il" to "he",
                "rs" to "sr",
                "se" to "sv",
                "si" to "sl",
                "ua" to "uk",
                "ir" to "fa",
                "pk" to "ur",
                "vn" to "vi",
            )

        /** Where several are, or whose code means something else as a language. */
        private val MIXED = setOf("be", "ch", "ca", "af", "exyu", "in")

        private fun local(seconds: Long): LocalDateTime =
            LocalDateTime.ofInstant(Instant.ofEpochSecond(seconds), ZoneId.systemDefault())

        fun dayOf(seconds: Long): LocalDate = local(seconds).toLocalDate()

        /** When the evening starts. Until 5 in the morning, it is still the last one. */
        fun eveningOf(seconds: Long): Long =
            dayOf(seconds - 5 * 3600).atTime(LocalTime.of(20, 45)).atZone(ZoneId.systemDefault()).toEpochSecond()
    }
}

val LocalWords = staticCompositionLocalOf<Words> { error("used outside of the app") }
