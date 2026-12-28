package app.canapp.player

import android.content.Context
import android.net.Uri
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.HttpDataSource.InvalidResponseCodeException
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.hls.HlsMediaSource
import androidx.media3.exoplayer.hls.playlist.DefaultHlsPlaylistTracker
import androidx.media3.exoplayer.hls.playlist.HlsMediaPlaylist
import androidx.media3.exoplayer.hls.playlist.HlsMultivariantPlaylist
import androidx.media3.exoplayer.hls.playlist.HlsPlaylist
import androidx.media3.exoplayer.hls.playlist.HlsPlaylistParser
import androidx.media3.exoplayer.hls.playlist.HlsPlaylistParserFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy.LoadErrorInfo
import androidx.media3.exoplayer.upstream.ParsingLoadable
import java.io.IOException
import okhttp3.OkHttpClient

/** How far behind the newest part someone watches live, in seconds. */
const val LIVE_BEHIND = 5

/** The one player of the device, for all that is watched while its page is open. */
@OptIn(UnstableApi::class)
fun newPlayer(context: Context, http: OkHttpClient): ExoPlayer {
    val sources = HlsMediaSource.Factory(OkHttpDataSource.Factory(http))
    // Pictures are kept in the memory of the app, which is small on a television.
    val memory = (Runtime.getRuntime().maxMemory() * 2 / 5).coerceIn(40L shl 20, 144L shl 20).toInt()
    val load =
        DefaultLoadControl.Builder()
            // A channel begins with a single part of two seconds.
            .setBufferDurationsMs(60_000, 60_000, 1_000, 2_000)
            .setBackBuffer(12_000, true)
            .setTargetBufferBytes(memory)
            .setPrioritizeTimeOverSizeThresholds(false)
            .build()
    val film = AudioAttributes.Builder().setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).setUsage(C.USAGE_MEDIA).build()
    return ExoPlayer.Builder(context, DefaultRenderersFactory(context).setEnableDecoderFallback(true), sources)
        .setLoadControl(load)
        .setAudioAttributes(film, true)
        .setHandleAudioBecomingNoisy(true)
        .build()
        .apply {
            trackSelectionParameters =
                trackSelectionParameters.buildUpon().setTrackTypeDisabled(C.TRACK_TYPE_TEXT, true).build()
        }
}

@OptIn(UnstableApi::class)
fun streamOf(address: String, live: Boolean, http: OkHttpClient): MediaSource {
    val still = MediaItem.LiveConfiguration.Builder().setMinPlaybackSpeed(1f).setMaxPlaybackSpeed(1f)
    val item =
        MediaItem.Builder()
            .setUri(address)
            .setLiveConfiguration(still.setTargetOffsetMs(LIVE_BEHIND * 1000L).build())
            .build()
    return HlsMediaSource.Factory(OkHttpDataSource.Factory(http))
        .setPlaylistParserFactory(Playlists(live))
        .setPlaylistTrackerFactory { sources, errors, playlists, cmcd, executor ->
            // The server waits while a film is far enough ahead, and says itself when a stream is over.
            DefaultHlsPlaylistTracker(sources, errors, playlists, cmcd, Double.MAX_VALUE, executor)
        }
        .setLoadErrorHandlingPolicy(Errors)
        .createMediaSource(item)
}

/** "Not found" is the server saying that the stream failed. Asking again only takes time. */
@OptIn(UnstableApi::class) fun isOver(e: IOException) = e is InvalidResponseCodeException && e.responseCode == 404

@OptIn(UnstableApi::class)
private object Errors : DefaultLoadErrorHandlingPolicy() {
    override fun getRetryDelayMsFor(info: LoadErrorInfo) =
        if (isOver(info.exception)) C.TIME_UNSET else super.getRetryDelayMsFor(info)
}

@OptIn(UnstableApi::class)
private class Playlists(private val live: Boolean) : HlsPlaylistParserFactory {
    override fun createPlaylistParser() = parser(HlsPlaylistParser())

    override fun createPlaylistParser(all: HlsMultivariantPlaylist, before: HlsMediaPlaylist?) =
        parser(HlsPlaylistParser(all, before))

    private fun parser(parser: HlsPlaylistParser) =
        ParsingLoadable.Parser<HlsPlaylist> { uri: Uri, input ->
            parser.parse(uri, adapted(input.reader().readText(), live).byteInputStream())
        }
}

private val DATE = Regex("#EXT-X-PROGRAM-DATE-TIME:.*\n")
private val LENGTH = Regex("(?<=#EXT-X-TARGETDURATION:)\\d+")

/**
 * The list of the parts, as this player should see it.
 *
 * With dates it would compare them with the clock of this device, which can be wrong: only the length of the list
 * counts here. And it asks for a list again after the length of a part. What ends is received faster than that, and its
 * parts can be long: every two seconds, or the picture stops at the end of the first one.
 */
fun adapted(list: String, live: Boolean) = list.replace(DATE, "").let { if (live) it else it.replace(LENGTH, "2") }
