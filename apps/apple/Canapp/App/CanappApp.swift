import SwiftUI

@main
struct CanappApp: App {
    @State private var canapp = Canapp()
    #if os(iOS)
        @UIApplicationDelegateAdaptor private var turning: Turning
    #endif

    init() {
        #if os(iOS)
            // The system's bars take the font of the app, and nothing else.
            let bar = UINavigationBar.appearance()
            let font = { UIFont(name: "Onest-Bold", size: $0) ?? .boldSystemFont(ofSize: $0) }
            bar.largeTitleTextAttributes = [.font: UIFontMetrics(forTextStyle: .largeTitle).scaledFont(for: font(32))]
            bar.titleTextAttributes = [.font: font(17)]
        #endif
    }

    var body: some Scene {
        WindowGroup { Root(canapp: canapp) }
    }
}

#if os(iOS)
    /// A phone is held upright, except to watch: then it can be turned.
    final class Turning: NSObject, UIApplicationDelegate {
        private static let phone = UIDevice.current.userInterfaceIdiom == .phone
        private static var allowed = phone ? UIInterfaceOrientationMask.portrait : .all

        func application(
            _ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?
        ) -> UIInterfaceOrientationMask { Self.allowed }

        /// Downloads arrived while the app was not there.
        func application(
            _ application: UIApplication, handleEventsForBackgroundURLSession id: String,
            completionHandler: @escaping () -> Void
        ) { Courier.done[id] = completionHandler }

        /// Turns the picture if it has to be.
        static func allow(_ orientations: UIInterfaceOrientationMask) {
            guard phone else { return }
            allowed = orientations
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            for scene in scenes {
                var top = scene.keyWindow?.rootViewController
                while let next = top?.presentedViewController { top = next }
                top?.setNeedsUpdateOfSupportedInterfaceOrientations()
                scene.requestGeometryUpdate(.iOS(interfaceOrientations: orientations))
            }
        }
    }
#endif
