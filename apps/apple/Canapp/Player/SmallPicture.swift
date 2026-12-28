#if os(iOS)
    import AVKit
    import Observation

    /// The picture in a corner, over the other pages and apps.
    @Observable
    final class SmallPicture: NSObject, AVPictureInPictureControllerDelegate {
        private(set) var isActive = false
        private(set) var isPossible = false
        @ObservationIgnored private weak var theatre: Theatre?
        @ObservationIgnored private let controller: AVPictureInPictureController?
        @ObservationIgnored private var watching: NSKeyValueObservation?
        @ObservationIgnored private var returning = false

        init(of theatre: Theatre) {
            self.theatre = theatre
            controller = AVPictureInPictureController(playerLayer: theatre.picture.picture)
            super.init()
            controller?.delegate = self
            // Who goes home while watching goes on watching.
            controller?.canStartPictureInPictureAutomaticallyFromInline = true
            watching = controller?.observe(\.isPictureInPicturePossible, options: [.initial, .new]) {
                [weak self] _, change in
                let possible = change.newValue ?? false
                Task { @MainActor in self?.isPossible = possible }
            }
        }

        func start() { controller?.startPictureInPicture() }

        func stop() { controller?.stopPictureInPicture() }

        func pictureInPictureControllerWillStartPictureInPicture(_ controller: AVPictureInPictureController) {
            isActive = true
        }

        func pictureInPictureControllerDidStartPictureInPicture(_ controller: AVPictureInPictureController) {
            // The page gives way to what is under it.
            if UIApplication.shared.applicationState == .active { theatre?.shown = false }
        }

        func pictureInPictureController(
            _ controller: AVPictureInPictureController, failedToStartPictureInPictureWithError error: any Error
        ) { isActive = false }

        func pictureInPictureController(
            _ controller: AVPictureInPictureController,
            restoreUserInterfaceForPictureInPictureStopWithCompletionHandler done: @escaping (Bool) -> Void
        ) {
            returning = true
            theatre?.shown = true
            done(true)
        }

        func pictureInPictureControllerDidStopPictureInPicture(_ controller: AVPictureInPictureController) {
            isActive = false
            // Closed, and not made large again.
            if !returning, theatre?.shown == false { theatre?.close() }
            if !returning, UIApplication.shared.applicationState == .background { theatre?.leave() }
            returning = false
        }
    }
#endif
