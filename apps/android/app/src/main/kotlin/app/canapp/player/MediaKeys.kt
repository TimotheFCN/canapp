package app.canapp.player

import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalContext

/** The keys of headphones and of the system, what the assistant is asked, and what they show. */
@Composable
fun MediaKeys(playback: Playback, title: String, more: String?, picture: String?, skip: (Int) -> Unit) {
    val context = LocalContext.current
    val now by rememberUpdatedState(playback)
    val beside by rememberUpdatedState(skip)
    val session = remember { MediaSession(context, "canapp") }
    DisposableEffect(session) {
        session.setCallback(
            object : MediaSession.Callback() {
                override fun onPlay() {
                    if (now.paused) now.toggle()
                }

                override fun onPause() {
                    if (!now.paused) now.toggle()
                }

                override fun onStop() = onPause()

                override fun onFastForward() = now.jump(10)

                override fun onRewind() = now.jump(-10)

                override fun onSkipToNext() = beside(1)

                override fun onSkipToPrevious() = beside(-1)

                override fun onSeekTo(position: Long) {
                    if (!now.channel) now.seek(position / 1000.0)
                }
            },
        )
        session.isActive = true
        onDispose(session::release)
    }
    val length = playback.playing?.duration
    LaunchedEffect(title, more, picture, length) {
        session.setMetadata(
            MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, more)
                .putString(MediaMetadata.METADATA_KEY_ART_URI, picture)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, if (length == null) -1 else length * 1000L)
                .build(),
        )
    }
    LaunchedEffect(playback, playback.paused, playback.waiting) {
        val state =
            when {
                playback.waiting -> PlaybackState.STATE_BUFFERING
                playback.paused -> PlaybackState.STATE_PAUSED
                else -> PlaybackState.STATE_PLAYING
            }
        val position =
            if (playback.channel) PlaybackState.PLAYBACK_POSITION_UNKNOWN else (playback.time * 1000).toLong()
        session.setPlaybackState(
            PlaybackState.Builder()
                .setActions(ACTIONS)
                .setState(state, position, if (playback.paused) 0f else 1f)
                .build(),
        )
    }
}

private const val ACTIONS =
    PlaybackState.ACTION_PLAY or
        PlaybackState.ACTION_PAUSE or
        PlaybackState.ACTION_PLAY_PAUSE or
        PlaybackState.ACTION_STOP or
        PlaybackState.ACTION_FAST_FORWARD or
        PlaybackState.ACTION_REWIND or
        PlaybackState.ACTION_SKIP_TO_NEXT or
        PlaybackState.ACTION_SKIP_TO_PREVIOUS or
        PlaybackState.ACTION_SEEK_TO
