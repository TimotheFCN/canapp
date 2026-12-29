import MediaPlayer

/// The keys of headphones and of the system, what Siri is asked, and what they show.
final class SystemControls {
    private struct Shown: Equatable {
        var title = ""
        var more: String?
        var picture: URL?
        var length: Int?
        var paused = false
        var waiting = false
        /// When it began, if it did not stop since: this only changes when someone moves in it.
        var since = 0
    }

    private var tasks: [Task<Void, Never>] = []
    private var targets: [(MPRemoteCommand, Any)] = []
    private var artwork: (of: URL, image: MPMediaItemArtwork)?

    init(theatre: Theatre) {
        let center = MPRemoteCommandCenter.shared()
        func on(_ command: MPRemoteCommand, _ act: @escaping @MainActor (Playback, MPRemoteCommandEvent) -> Void) {
            let target = command.addTarget { [weak theatre] event in
                // The system calls this on the main thread.
                nonisolated(unsafe) let event = event
                return MainActor.assumeIsolated {
                    guard let playback = theatre?.playback else { return .noActionableNowPlayingItem }
                    act(playback, event)
                    return .success
                }
            }
            targets.append((command, target))
        }
        on(center.playCommand) { playback, _ in playback.play() }
        on(center.pauseCommand) { playback, _ in playback.pause() }
        on(center.stopCommand) { playback, _ in playback.pause() }
        on(center.togglePlayPauseCommand) { playback, _ in playback.toggle() }
        center.skipForwardCommand.preferredIntervals = [10]
        center.skipBackwardCommand.preferredIntervals = [10]
        on(center.skipForwardCommand) { playback, _ in playback.jump(10) }
        on(center.skipBackwardCommand) { playback, _ in playback.jump(-10) }
        on(center.changePlaybackPositionCommand) { playback, event in
            guard !playback.channel, let to = event as? MPChangePlaybackPositionCommandEvent else { return }
            playback.seek(to: to.positionTime)
        }
        on(center.nextTrackCommand) { [weak theatre] playback, _ in
            if playback.channel { theatre?.zap(1) } else { theatre?.around?.following?() }
        }
        on(center.previousTrackCommand) { [weak theatre] playback, _ in
            if playback.channel { theatre?.zap(-1) } else { playback.seek(to: 0) }
        }
        tasks.append(
            Task { [weak self, weak theatre] in
                for await shown in Observations({ [weak theatre] in Self.shown(theatre) }) {
                    self?.show(shown, theatre?.playback)
                }
            })
    }

    func close() {
        tasks.forEach { $0.cancel() }
        for (command, target) in targets { command.removeTarget(target) }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
    }

    private static func shown(_ theatre: Theatre?) -> Shown {
        guard let theatre, let playback = theatre.playback, let around = theatre.around else { return Shown() }
        let title = playback.wanted.title
        let profile = theatre.session.profile.id
        let place = EpisodeCard.Place(season: playback.wanted.season, number: playback.wanted.number)
        let picture =
            playback.channel
            ? theatre.session.server.logo(title, for: profile)
            : Width.middle.of(theatre.session.downloads.one(profile, title.id, place)?.poster ?? title.image)
        return Shown(
            title: around.name, more: around.more, picture: picture, length: playback.playing?.duration,
            paused: playback.paused, waiting: playback.waiting,
            since: Int((playback.paused ? playback.time : Clock.present - playback.time).rounded()))
    }

    private func show(_ shown: Shown, _ playback: Playback?) {
        guard let playback else { return }
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: shown.title,
            MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.video.rawValue,
            MPNowPlayingInfoPropertyPlaybackRate: shown.paused || shown.waiting ? 0.0 : 1.0,
        ]
        info[MPMediaItemPropertyArtist] = shown.more
        if let length = shown.length {
            info[MPMediaItemPropertyPlaybackDuration] = Double(length)
            info[MPNowPlayingInfoPropertyElapsedPlaybackTime] = playback.time
        } else {
            info[MPNowPlayingInfoPropertyIsLiveStream] = true
        }
        if let artwork, artwork.of == shown.picture { info[MPMediaItemPropertyArtwork] = artwork.image }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
        guard let url = shown.picture, artwork?.of != url else { return }
        tasks.append(
            Task { [weak self] in
                guard let image = await Pictures.all.get(url, size: 600), !Task.isCancelled else { return }
                // Called from anywhere.
                let give: @Sendable (CGSize) -> UIImage = { _ in image }
                let made = MPMediaItemArtwork(boundsSize: image.size, requestHandler: give)
                self?.artwork = (url, made)
                MPNowPlayingInfoCenter.default().nowPlayingInfo?[MPMediaItemPropertyArtwork] = made
            })
    }
}
