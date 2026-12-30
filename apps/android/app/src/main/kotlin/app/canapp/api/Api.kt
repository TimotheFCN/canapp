// Written by packages/api/generate-kotlin.ts from openapi.json. Do not edit: run `pnpm api`.
@file:OptIn(ExperimentalSerializationApi::class)

package app.canapp.api

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonClassDiscriminator

/** Every address of the server. An answer that is not a success throws a [Refused]. */
abstract class Api : Transport() {
    suspend fun accounts(): List<AccountCard> =
        ask("GET", "/api/accounts")

    suspend fun addAccount(body: NewAccount): Account =
        ask("POST", "/api/accounts", body = encode(body))

    suspend fun removeAccount(id: Long) =
        send("DELETE", "/api/accounts/${segment(id)}")

    suspend fun resetAccount(id: Long, body: Password) =
        send("PUT", "/api/accounts/${segment(id)}/password", body = encode(body))

    suspend fun setRights(id: Long, body: Rights) =
        send("PUT", "/api/accounts/${segment(id)}/rights", body = encode(body))

    suspend fun shareAccount(id: Long) =
        send("POST", "/api/accounts/${segment(id)}/share")

    suspend fun channels(profile: Long, market: String, event: Boolean? = null): List<Channel> =
        ask("GET", "/api/channels", query = listOf("profile" to profile, "market" to market, "event" to event))

    suspend fun devices(): List<Device> =
        ask("GET", "/api/devices")

    suspend fun approve(body: TypedCode) =
        send("POST", "/api/devices", body = encode(body))

    suspend fun dismiss(id: Long) =
        send("DELETE", "/api/devices/${segment(id)}")

    suspend fun door(): DoorView =
        ask("GET", "/api/door")

    suspend fun enter(body: SignIn) =
        send("POST", "/api/door", body = encode(body))

    suspend fun askCode(): Code =
        ask("POST", "/api/door/code")

    suspend fun collectCode(secret: String): Int =
        status("POST", "/api/door/code/${segment(secret)}")

    suspend fun download(body: NewDownload): List<Download> =
        ask("POST", "/api/downloads", body = encode(body))

    suspend fun kept(body: OnDevice): List<Download> =
        ask("POST", "/api/downloads/kept", body = encode(body))

    suspend fun removeDownload(id: String) =
        send("DELETE", "/api/downloads/${segment(id)}")

    suspend fun episodes(profile: Long, id: String): Episodes =
        ask("GET", "/api/episodes", query = listOf("profile" to profile, "id" to id))

    suspend fun evening(profile: Long, market: String, from: Long): Map<String, List<Programme>> =
        ask("GET", "/api/evening", query = listOf("profile" to profile, "market" to market, "from" to from))

    suspend fun keep(profile: Long, id: String) =
        send("PUT", "/api/favourite", query = listOf("profile" to profile, "id" to id))

    suspend fun unkeep(profile: Long, id: String) =
        send("DELETE", "/api/favourite", query = listOf("profile" to profile, "id" to id))

    suspend fun genres(profile: Long, kind: Kind): List<Group> =
        ask("GET", "/api/genres", query = listOf("profile" to profile, "kind" to kind.word))

    suspend fun home(profile: Long): Home =
        ask("GET", "/api/home", query = listOf("profile" to profile))

    suspend fun markets(): List<Group> =
        ask("GET", "/api/markets")

    suspend fun metadata(): MetadataState =
        ask("GET", "/api/metadata")

    suspend fun connectMetadata(body: NewMetadata) =
        send("PUT", "/api/metadata", body = encode(body))

    suspend fun disconnectMetadata() =
        send("DELETE", "/api/metadata")

    suspend fun changePassword(body: Password) =
        send("PUT", "/api/password", body = encode(body))

    suspend fun platforms(profile: Long, kind: Kind? = null): List<Platform> =
        ask("GET", "/api/platforms", query = listOf("profile" to profile, "kind" to kind?.word))

    suspend fun orderPlatforms(body: PlatformOrder) =
        send("PUT", "/api/platforms", body = encode(body))

    suspend fun play(body: Request): Playing =
        ask("POST", "/api/play", body = encode(body))

    suspend fun profiles(): List<Profile> =
        ask("GET", "/api/profiles")

    suspend fun addProfile(body: NewProfile): Profile =
        ask("POST", "/api/profiles", body = encode(body))

    suspend fun closeProfile() =
        send("POST", "/api/profiles/close")

    suspend fun changeProfile(id: Long, body: NewProfile): Profile =
        ask("PUT", "/api/profiles/${segment(id)}", body = encode(body))

    suspend fun removeProfile(id: Long) =
        send("DELETE", "/api/profiles/${segment(id)}")

    suspend fun openProfile(id: Long, body: Pin) =
        send("POST", "/api/profiles/${segment(id)}/open", body = encode(body))

    suspend fun setPin(id: Long, body: Pin) =
        send("PUT", "/api/profiles/${segment(id)}/pin", body = encode(body))

    suspend fun removePin(id: Long) =
        send("DELETE", "/api/profiles/${segment(id)}/pin")

    suspend fun progress(body: Progress) =
        send("PUT", "/api/progress", body = encode(body))

    suspend fun forget(profile: Long, id: String) =
        send("DELETE", "/api/progress", query = listOf("profile" to profile, "id" to id))

    suspend fun schedule(profile: Long, id: String): Schedule =
        ask("GET", "/api/schedule", query = listOf("profile" to profile, "id" to id))

    suspend fun search(profile: Long, q: String? = null, kind: Kind? = null, genre: String? = null, platform: Int? = null, sort: Sort? = null, event: Boolean? = null, home: String? = null, limit: Int? = null, offset: Int? = null): List<Title> =
        ask("GET", "/api/search", query = listOf("profile" to profile, "q" to q, "kind" to kind?.word, "genre" to genre, "platform" to platform, "sort" to sort?.word, "event" to event, "home" to home, "limit" to limit, "offset" to offset))

    suspend fun searchProgrammes(profile: Long, q: String): List<Showing> =
        ask("GET", "/api/search/programmes", query = listOf("profile" to profile, "q" to q))

    suspend fun similar(profile: Long, id: String): List<Title> =
        ask("GET", "/api/similar", query = listOf("profile" to profile, "id" to id))

    suspend fun sources(): List<Source> =
        ask("GET", "/api/sources")

    suspend fun addSource(body: NewSource) =
        send("POST", "/api/sources", body = encode(body))

    suspend fun changeSource(id: Long, body: NewSource) =
        send("PUT", "/api/sources/${segment(id)}", body = encode(body))

    suspend fun removeSource(id: Long) =
        send("DELETE", "/api/sources/${segment(id)}")

    suspend fun refreshSource(id: Long) =
        send("POST", "/api/sources/${segment(id)}/refresh")

    suspend fun stop(id: String) =
        send("POST", "/api/stop/${segment(id)}")

    suspend fun title(profile: Long, id: String): Page =
        ask("GET", "/api/title", query = listOf("profile" to profile, "id" to id))

    suspend fun trust(body: Password) =
        send("POST", "/api/trust", body = encode(body))
}

@Serializable
data class Account(
    val id: Long,
    val kind: AccountKind,
    /** Whether it may add sources of its own. */
    @SerialName("may_add_sources") val mayAddSources: Boolean,
    /** Also typed to sign in. */
    val name: String,
)

/** An account, for the administrator. The names of its people stay in it. */
@Serializable
data class AccountCard(
    val id: Long,
    val kind: AccountKind,
    /** Whether it may add sources of its own. */
    @SerialName("may_add_sources") val mayAddSources: Boolean,
    /** Also typed to sign in. */
    val name: String,
    val devices: Int,
    val profiles: Int,
    /** See `Rights`. */
    val screens: Int? = null,
    /** How many sources it added. */
    val sources: Int,
)

@Serializable
enum class AccountKind(val word: String) {
    @SerialName("admin") Admin("admin"),
    @SerialName("personal") Personal("personal"),
    @SerialName("shared") Shared("shared"),
}

@Serializable
data class Channel(
    val favourite: Boolean,
    val next: Programme? = null,
    val now: Programme? = null,
    /** How many days back its programmes can be watched. */
    @SerialName("replay_days") val replayDays: Long,
    val title: Title,
    /** What it is about: "sport", "news"... */
    val topic: String? = null,
)

/** For a device that wants to come in without a password. */
@Serializable
data class Code(
    /** To type on a device that is already in. */
    val code: String,
    /** To ask whether that happened. Not to be shown. */
    val secret: String,
)

/** What a film or series is about. */
@Serializable
data class Details(
    /** From what age, in the country of the server's language. */
    val age: Int? = null,
    /** A wide picture. */
    val backdrop: String? = null,
    val cast: List<String> = emptyList(),
    val director: String? = null,
    /** As written by the source, in any language. */
    val genres: List<String> = emptyList(),
    val minutes: Int? = null,
    val plot: String? = null,
)

/** A signed-in device. */
@Serializable
data class Device(
    /** Unix seconds. */
    val added: Long,
    /** The one asking. */
    val here: Boolean,
    val id: Long,
    val name: String,
    val seen: Long,
)

@Serializable
enum class DoorState(val word: String) {
    @SerialName("new") New("new"),
    @SerialName("closed") Closed("closed"),
    @SerialName("open") Open("open"),
}

@Serializable
data class DoorView(
    val account: Account? = null,
    val state: DoorState,
)

/** Why a person may want to look at a match. */
@Serializable
enum class Doubt(val word: String) {
    @SerialName("wrong-id") WrongId("wrong-id"),
    @SerialName("other-title") OtherTitle("other-title"),
    @SerialName("other-length") OtherLength("other-length"),
}

/**
 * A film or an episode that a device keeps, or will. Its files are
 * `film.mp4`, `playing.json` (a `Playing`), both at `/api/downloads/<id>/`.
 * They can be asked for at once: the answer comes when they are there.
 */
@Serializable
data class Download(
    val id: String,
    val number: Int,
    val quality: Quality,
    /** 0 for a film. */
    val season: Int,
    /** How much of it the server has got from the source, from 0 to 1. */
    val share: Double,
    /** Of its file in bytes, once it is known. */
    val size: Long? = null,
    val state: DownloadState,
    val title: String,
    val version: Long,
    val watched: Watch? = null,
)

@Serializable
enum class DownloadState(val word: String) {
    @SerialName("waiting") Waiting("waiting"),
    @SerialName("fetching") Fetching("fetching"),
    @SerialName("preparing") Preparing("preparing"),
    @SerialName("ready") Ready("ready"),
    @SerialName("received") Received("received"),
    @SerialName("full") Full("full"),
    @SerialName("unavailable") Unavailable("unavailable"),
}

@Serializable
data class EpisodeCard(
    val image: String? = null,
    val minutes: Int? = null,
    val name: String? = null,
    val number: Int,
    val plot: String? = null,
    val season: Int,
)

/** The episodes of a series. */
@Serializable
data class Episodes(
    /** See `Page::complete`. */
    val complete: Boolean,
    val episodes: List<EpisodeCard>,
)

/** Where a fact comes from, weakest first. */
@Serializable
enum class Evidence(val word: String) {
    @SerialName("label") Label("label"),
    @SerialName("declared") Declared("declared"),
}

/** A title worth a large picture. */
@Serializable
data class Featured(
    val details: Details,
    val title: Title,
)

@Serializable
data class Group(
    val id: String,
    val titles: Int,
)

/** The most precise word last. */
@Serializable
enum class Hdr(val word: String) {
    @SerialName("hdr10") Hdr10("hdr10"),
    @SerialName("hdr10-plus") Hdr10Plus("hdr10-plus"),
    @SerialName("dolby-vision") DolbyVision("dolby-vision"),
}

@Serializable
data class Home(
    val favourites: List<Title>,
    val featured: List<Featured>,
    val live: List<Channel>,
    val resume: List<Resume>,
    val rows: List<Row>,
)

@Serializable
enum class Kind(val word: String) {
    @SerialName("movie") Movie("movie"),
    @SerialName("series") Series("series"),
    @SerialName("live") Live("live"),
}

/** Never contains the token. */
@Serializable
data class MetadataState(
    /** The service did not answer, or not accept the token any more. */
    val failing: Boolean,
    /** Nothing if there is no token. */
    val language: String? = null,
    /** Titles still to be asked about. */
    val left: Int,
)

@Serializable
data class NewAccount(
    val name: String,
    val password: String,
    /** For several people, each with their profile. */
    val shared: Boolean,
)

@Serializable
data class NewDownload(
    /** Those of the season. */
    val numbers: List<Int> = emptyList(),
    /** The random name that the device also plays under. */
    val player: String,
    val profile: Long,
    /** For episodes. */
    val season: Int? = null,
    val title: String,
    /** The one to keep. An episode it does not have comes from one like it. */
    val version: Long,
)

@Serializable
data class NewMetadata(
    /** Language of titles and descriptions, such as "fr". */
    val language: String,
    /**
     * The personal key or token from the service's site. Never shown again.
     * Without it, the one given before is kept.
     */
    val token: String? = null,
)

@Serializable
data class NewProfile(
    /** Only sees what is for children. */
    val child: Boolean = false,
    /** Index in the apps' palette. */
    val colour: Int,
    /** Language of the interface and of the sound, such as "fr". */
    val language: String,
    /** Country whose channels come first. */
    val market: String,
    val name: String,
    /** Prefers the original sound with subtitles. */
    val original: Boolean = false,
)

@Serializable
data class NewSource(
    /**
     * The accounts that may use it; everyone if there is none. Only the
     * administrator chooses: what others add is for their account.
     */
    val accounts: List<Long>? = null,
    /** Country of names that do not say. */
    val market: String? = null,
    val name: String,
    val password: String? = null,
    /** Streams the subscription allows at the same time. */
    val streams: Int,
    /** The login. To change something else, all three can be left out. */
    val url: String? = null,
    val username: String? = null,
)

/** What a device has, told to learn what it may keep. */
@Serializable
data class OnDevice(
    val player: String,
    val profile: Long,
    /** Those whose files arrived: the server does not need its own any more. */
    val received: List<String> = emptyList(),
)

@Serializable
data class Page(
    /** Whether the sources said everything they know. Otherwise, ask again soon. */
    val complete: Boolean,
    /** Here the genres are ours, not the source's words. */
    val details: Details,
    val favourite: Boolean,
    /** Where it can be seen in this person's country, besides here. */
    val platforms: List<Platform>,
    val title: Title,
    val versions: List<Version>,
    /** For a film, at most one. */
    val watched: List<Watch>,
)

@Serializable
data class Password(
    val password: String,
)

@Serializable
data class Pin(
    val pin: String,
)

@Serializable
data class Platform(
    val id: Int,
    /** A square picture. */
    val logo: String? = null,
    val name: String,
)

@Serializable
data class PlatformOrder(
    /** Numbers of platforms. Those left out come after. */
    val order: List<Int>,
    val profile: Long,
)

@Serializable
data class Playing(
    /** Where the player finds the HLS playlist. */
    val address: String,
    /**
     * Exactly where the playlist starts, counted like `Request::at`: a little
     * before what was asked, where the picture can start. Nothing for a channel
     * that is watched live.
     */
    val at: Double? = null,
    val audio: List<Track>,
    @SerialName("audio_playing") val audioPlaying: Int? = null,
    /**
     * How many seconds late a channel is received live, if that is known. What
     * was `now - delay` is on.
     */
    val delay: Double? = null,
    /** Unknown for a channel. */
    val duration: Int? = null,
    /**
     * Where to start watching, in seconds from there. There may be no picture
     * before.
     */
    val from: Double,
    /** To stop it. */
    val id: String,
    /** What the person can choose, best first. "sd" also stands for unknown. */
    val qualities: List<Quality>,
    val quality: Quality,
    /**
     * Each at `subtitles-<index>.vtt`, next to the playlist. Their times count
     * from the beginning of the film, not of the playlist. `main.m3u8`, there
     * too, is for players that show them by themselves: each has its number for
     * a name.
     */
    val subtitles: List<Track>,
    @SerialName("subtitles_in") val subtitlesIn: Quality? = null,
    @SerialName("subtitles_suggested") val subtitlesSuggested: Int? = null,
    val version: Long,
    /**
     * This version and those a person would not tell from it: the same language
     * and quality. Another one can be right when this one shows something else.
     */
    val versions: List<Long>,
)

@Serializable
data class Profile(
    /** Only sees what is for children. */
    val child: Boolean = false,
    /** Index in the apps' palette. */
    val colour: Int,
    /** Language of the interface and of the sound, such as "fr". */
    val language: String,
    /** Country whose channels come first. */
    val market: String,
    val name: String,
    /** Prefers the original sound with subtitles. */
    val original: Boolean = false,
    val id: Long,
    /** The PIN must be given on this device. */
    val locked: Boolean,
    /** Others cannot enter it. */
    val pin: Boolean,
)

/** One line of a TV guide. Times are Unix seconds. */
@Serializable
data class Programme(
    val description: String? = null,
    /** The guide's identifier of the channel. */
    val guide: String,
    val start: Long,
    val stop: Long,
    val subtitle: String? = null,
    val title: String,
)

@Serializable
data class Progress(
    val duration: Int,
    val number: Int,
    /** Seconds since the beginning. */
    val position: Int,
    val season: Int,
    val profile: Long,
    /**
     * When, in Unix seconds, for what was watched without the server. Now by
     * default.
     */
    val seen: Long? = null,
    val title: String,
    val version: Long,
)

/** What a sound or subtitle track is for. */
@Serializable
enum class Purpose(val word: String) {
    @SerialName("everything") Everything("everything"),
    @SerialName("forced") Forced("forced"),
    @SerialName("hearing") Hearing("hearing"),
    @SerialName("described") Described("described"),
    @SerialName("commentary") Commentary("commentary"),
}

@Serializable
enum class Quality(val word: String) {
    @SerialName("sd") Sd("sd"),
    @SerialName("hd") Hd("hd"),
    @SerialName("fhd") Fhd("fhd"),
    @SerialName("uhd") Uhd("uhd"),
}

/** Why nothing plays, in terms a person can act on. */
@Serializable
@JsonClassDiscriminator("reason")
sealed interface Refusal {
    /**
     * Every stream the sources allow is in use, or every screen the account has.
     * `watching` are the people of the same account who use some: nothing is
     * said of the others, so there can be none.
     */
    @Serializable
    @SerialName("busy")
    data class Busy(
        val watching: List<String>,
    ) : Refusal

    /** The sources did not deliver. */
    @Serializable
    @SerialName("unreachable")
    data object Unreachable : Refusal

    /** The device cannot show any version. */
    @Serializable
    @SerialName("unsupported")
    data object Unsupported : Refusal

    /** The title comes from a file, not from a subscription. */
    @Serializable
    @SerialName("not-playable")
    data object NotPlayable : Refusal

    /** No source kept that moment of the channel. */
    @Serializable
    @SerialName("no-replay")
    data object NoReplay : Refusal

    /** The same player asked for something else meanwhile. */
    @Serializable
    @SerialName("replaced")
    data object Replaced : Refusal
}

@Serializable
data class Request(
    /**
     * Where to start. For a film or an episode: seconds from the beginning,
     * which is the default. For a channel: a past moment in Unix seconds, or
     * what is on now.
     */
    val at: Long? = null,
    /** An audio track of `Playing::audio`. */
    val audio: Int? = null,
    /**
     * Versions that just failed in this player, or that the person does not want:
     * they show something else than they should. Similar ones are tried before.
     */
    val avoid: List<Long> = emptyList(),
    /**
     * Going back on a channel: the moment that was being watched. The answer is
     * before it, also when the source kept nothing just before.
     */
    val before: Double? = null,
    /** What the device can show: "h264", "hevc", "av1"... */
    val codecs: List<String>,
    /**
     * If `at` was counted back from what a channel shows live: the delay that
     * was believed, `Playing::delay` or zero.
     */
    val delay: Double? = null,
    val number: Int? = null,
    /**
     * A random name the player keeps while it is open. One player plays one
     * thing: a new request ends the previous one, even if it is still starting.
     */
    val player: String,
    val profile: Long,
    val quality: Quality? = null,
    val screen: Quality? = null,
    /** For an episode. */
    val season: Int? = null,
    /**
     * A language of the sound chosen by the person, for a version whose tracks
     * are not known yet.
     */
    val sound: String? = null,
    val title: String,
    /** Chosen by the person; otherwise the best one is. */
    val version: Long? = null,
)

/** Something to continue. `position` is 0 for the next episode of a series. */
@Serializable
data class Resume(
    val title: Title,
    val watch: Watch,
)

/** What the administrator allows an account. */
@Serializable
data class Rights(
    /** Its own sources. Those it has already stay. */
    @SerialName("may_add_sources") val mayAddSources: Boolean,
    /**
     * How many screens it may use at once with the sources of the
     * administrator; as many as they allow if there is none.
     */
    val screens: Int? = null,
)

@Serializable
data class Row(
    val kind: Kind? = null,
    val theme: Theme,
    val titles: List<Title>,
)

@Serializable
data class Schedule(
    val programmes: List<Programme>,
    /** How many days back they can be watched. */
    @SerialName("replay_days") val replayDays: Long,
)

/** A programme found by its name, and the channel that shows it. */
@Serializable
data class Showing(
    val channel: Title,
    val programme: Programme,
    /** How many days back this channel can be watched. */
    @SerialName("replay_days") val replayDays: Long,
)

@Serializable
data class SignIn(
    val name: String,
    val password: String,
)

@Serializable
enum class Sort(val word: String) {
    @SerialName("name") Name("name"),
    @SerialName("recent") Recent("recent"),
    @SerialName("popular") Popular("popular"),
}

/** Never contains the login. */
@Serializable
data class Source(
    /** The accounts that may use it; everyone if there is none. */
    val accounts: List<Long>? = null,
    val error: String? = null,
    val id: Long,
    val market: String? = null,
    val name: String,
    /** Imported from a file, it can be browsed but not played. */
    val playable: Boolean,
    /** Unix seconds. */
    val refreshed: Long? = null,
    val refreshing: Boolean,
    val streams: Int,
)

/** What the titles of a row have in common. */
@Serializable
@JsonClassDiscriminator("id")
sealed interface Theme {
    /** Chosen for this person. */
    @Serializable
    @SerialName("for-you")
    data object ForYou : Theme

    /** Like something they watched. */
    @Serializable
    @SerialName("because")
    data class Because(
        val name: String,
    ) : Theme

    /** What people look at this week. */
    @Serializable
    @SerialName("popular")
    data object Popular : Theme

    @Serializable
    @SerialName("new")
    data object New : Theme

    @Serializable
    @SerialName("genre")
    data class Genre(
        val genre: String,
    ) : Theme
}

/** A film, series or channel, as a card shows it. */
@Serializable
data class Title(
    val event: Boolean,
    val guide: String? = null,
    val id: String,
    val image: String? = null,
    val kind: Kind,
    val market: String? = null,
    val name: String,
    val versions: Int,
    /** A wide picture. */
    val wide: String? = null,
    val year: Int? = null,
)

@Serializable
data class Track(
    /** Its number in the file. */
    val index: Int,
    /** Two letters if known, such as "fr". */
    val language: String? = null,
    /** The market it is made for, if the file says: Canadian French is "ca". */
    val market: String? = null,
    /** As written in the file, often technical. */
    val name: String? = null,
    val purpose: Purpose,
)

@Serializable
data class TypedCode(
    /**
     * The account to sign the device in to: that of the person by default. Only
     * the administrator can choose another.
     */
    val account: Long? = null,
    val code: String,
)

/** One way to watch a title. */
@Serializable
data class Version(
    @SerialName("audio_channels") val audioChannels: Int? = null,
    @SerialName("audio_codec") val audioCodec: String? = null,
    @SerialName("catchup_days") val catchupDays: Int,
    val category: String? = null,
    val doubt: Doubt? = null,
    val hdr: Hdr? = null,
    val id: Long,
    val kbps: Int? = null,
    /** Those of the sound, once it was played. */
    val languages: List<String> = emptyList(),
    val market: String? = null,
    @SerialName("multi_audio") val multiAudio: Boolean,
    val name: String,
    /** From a source that this account added. */
    val personal: Boolean = false,
    val quality: Quality? = null,
    @SerialName("quality_from") val qualityFrom: Evidence? = null,
    val source: String,
    val subtitled: Boolean,
    /** Those of the subtitles that say everything, once the file was opened. */
    val subtitles: List<String>? = null,
    @SerialName("video_codec") val videoCodec: String? = null,
    /**
     * About how many kilobits a second of it takes: `kbps` if that is likely,
     * otherwise what is usual for such a picture.
     */
    val weight: Int,
)

/** How far a profile got. Films are season 0, number 0. */
@Serializable
data class Watch(
    val duration: Int,
    val number: Int,
    /** Seconds since the beginning. */
    val position: Int,
    val season: Int,
)
