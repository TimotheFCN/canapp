package app.canapp.player

import android.content.Context
import android.hardware.display.DisplayManager
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.os.Build
import android.view.Display
import app.canapp.api.Quality

/** What this device can show, without the server converting the picture. */
class Device(context: Context, tv: Boolean) {
    private val decoders = MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { !it.isEncoder }

    val codecs: List<String> = run {
        val fast = TYPES.filterValues { type -> decoders.any { it.decodes(type) && it.fast } }.keys
        // An emulator has only the slow ones.
        (if ("h264" in fast) fast else TYPES.filterValues { type -> decoders.any { it.decodes(type) } }.keys).toList()
    }

    /** The highest that is worth receiving. More than Full HD never shows on a phone. */
    val screen: Quality = run {
        val display = context.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
        val lines = display.supportedModes.maxOf { minOf(it.physicalWidth, it.physicalHeight) }
        val large = tv || context.resources.configuration.smallestScreenWidthDp >= 600
        when {
            lines > 1210 && large && decoders.any { it.shows4K } -> Quality.Uhd
            lines > 800 -> Quality.Fhd
            else -> Quality.Hd
        }
    }

    private companion object {
        val TYPES =
            mapOf(
                "h264" to "video/avc",
                "hevc" to "video/hevc",
                "av1" to "video/av01",
                "vp9" to "video/x-vnd.on2.vp9",
            )

        fun MediaCodecInfo.decodes(type: String) = supportedTypes.any { it.equals(type, ignoreCase = true) }

        val MediaCodecInfo.fast
            get() =
                if (Build.VERSION.SDK_INT >= 29) isHardwareAccelerated
                else !name.startsWith("OMX.google.") && !name.startsWith("c2.android.")

        val MediaCodecInfo.shows4K
            get() =
                TYPES.values.any { type ->
                    decodes(type) && getCapabilitiesForType(type).videoCapabilities?.isSizeSupported(3840, 2160) == true
                }
    }
}
