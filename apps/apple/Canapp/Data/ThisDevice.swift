import SwiftUI
import VideoToolbox

/// What this device is, and what it can show without the server converting the picture.
nonisolated enum ThisDevice {
    /// What the server calls it in the list of the signed-in devices.
    static let name: String = {
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
        #if os(tvOS)
            return "Canapp/\(version) (Apple TV)"
        #else
            return "Canapp/\(version) (\(MainActor.assumeIsolated { UIDevice.current.model }))"
        #endif
    }()

    static let isTV: Bool = {
        #if os(tvOS)
            true
        #else
            false
        #endif
    }()

    /// Without the hardware for it, AV1 empties a battery. VP9 cannot be sent to Apple's player.
    static let codecs = ["h264", "hevc"] + (VTIsHardwareDecodeSupported(kCMVideoCodecType_AV1) ? ["av1"] : [])

    /// The highest quality that is worth receiving. More than Full HD never shows on a phone.
    @MainActor static var screen: Quality {
        let scene = UIApplication.shared.connectedScenes.lazy.compactMap { $0 as? UIWindowScene }.first
        let size = scene?.screen.nativeBounds.size ?? .zero
        let lines = min(size.width, size.height)
        let large = UIDevice.current.userInterfaceIdiom != .phone
        return lines > 1210 && large ? .uhd : lines > 800 ? .fhd : .hd
    }
}
