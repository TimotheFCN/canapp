package app.canapp.data

import app.canapp.api.Api
import app.canapp.api.Kind
import app.canapp.api.Page
import app.canapp.api.Sort
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.minutes

/** All that the pages ask, in one place. The first word of a key is what [Cache.changed] takes. */
object Queries {
    /** The page of a title comes at once. What only its source knows follows. */
    private val SOON = 800.milliseconds

    val door = Query("door") { door() }
    val profiles = Query("profiles") { profiles() }
    val markets = Query("markets") { markets() }

    fun home(profile: Long) = Query("home $profile", fresh = 1.minutes) { home(profile) }

    fun genres(profile: Long, kind: Kind) = Query("genres $profile $kind") { genres(profile, kind) }

    fun platforms(profile: Long, kind: Kind? = null) = Query("platforms $profile $kind") { platforms(profile, kind) }

    fun title(profile: Long, id: String) =
        Query<Page>("title $profile $id", again = { SOON.takeIf { _ -> !it.complete } }) { title(profile, id) }

    fun episodes(profile: Long, id: String) =
        Query("episodes $profile $id", again = { SOON.takeIf { _ -> !it.complete } }) { episodes(profile, id) }

    fun similar(profile: Long, id: String) = Query("similar $profile $id") { similar(profile, id) }

    fun channels(profile: Long, market: String, event: Boolean = false) =
        Query("channels $profile $market $event", fresh = 1.minutes, again = { 2.minutes }) {
            channels(profile, market, event)
        }

    fun evening(profile: Long, market: String, from: Long) =
        Query("evening $profile $market $from") { evening(profile, market, from) }

    fun schedule(profile: Long, id: String) = Query("schedule $profile $id") { schedule(profile, id) }

    fun search(profile: Long, q: String, kind: Kind, home: String) =
        Query("search $profile $q $kind $home") { search(profile, q = q, kind = kind, home = home, limit = 30) }

    fun programmes(profile: Long, q: String) =
        Query("programmes $profile $q", fresh = 1.minutes) { searchProgrammes(profile, q) }

    fun offered(profile: Long, kind: Kind, platform: Int?, sort: Sort) =
        Query("offered $profile $kind $platform $sort") {
            search(profile, kind = kind, platform = platform, sort = sort, limit = 30)
        }

    /** How many titles are asked for at a time. */
    const val PAGE = 60

    /** Grows while someone goes down the page, which asks for the rest: see [browse]. */
    fun browse(profile: Long, kind: Kind, genre: String?, platform: Int?, sort: Sort) =
        Query("browse $profile $kind $genre $platform $sort", fresh = 1.hours) {
            browse(profile, kind, genre, platform, sort, offset = 0)
        }
}

suspend fun Api.browse(profile: Long, kind: Kind, genre: String?, platform: Int?, sort: Sort, offset: Int) =
    search(profile, kind = kind, genre = genre, platform = platform, sort = sort, limit = Queries.PAGE, offset = offset)
