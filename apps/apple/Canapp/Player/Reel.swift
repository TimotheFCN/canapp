import AVFoundation
import Observation

/// One stream of the server, in the player. Times are seconds since the beginning of the stream.
///
/// The player reads the same list as this, but says little about it, and gives up on one that stays the same: as when
/// a film is paused. A new item goes on from there in less than a tenth of a second.
final class Reel {
    enum Event {
        /// It plays, for the first time or again.
        case plays
        /// It is where it was asked to be, but paused there.
        case stands
        /// Nothing is ready to go on with.
        case waits
        case ended
        /// The server says that there is no more.
        case over
        /// The player cannot go on. `picture`: because of what it was given.
        case failed(picture: Bool)
        /// A part of this length took so long to come.
        case part(length: Double, took: Double)
    }

    private(set) var received = Received()
    let live: Bool
    private let player: AVPlayer
    private let address: URL
    private let list: URL
    private let cookies: [HTTPCookie]
    private let http: URLSession
    private let tell: (Event) -> Void
    private var item: AVPlayerItem?
    /// Where the player counts zero.
    private var base = 0.0
    /// Where the player must start, in its own time, until it is there.
    private var wished: Double?
    private var subtitles: Int?
    private var tasks: [Task<Void, Never>] = []
    /// What to undo when the item goes.
    private var undo: [() -> Void] = []
    /// How often the player complained that nothing changes.
    private var stale = 0
    private var revived = 0
    /// The picture stands still since then, though it should move.
    private var still: ContinuousClock.Instant?
    private var lastTime = 0.0
    /// The server did not answer since then.
    private var silent: ContinuousClock.Instant?
    /// The first part came.
    private var first: ContinuousClock.Instant?
    private var closed = false

    /// `address`: of all that is in the stream. `list`: of its picture, which is what counts here.
    init(
        in player: AVPlayer, address: URL, list: URL, cookies: [HTTPCookie], live: Bool, from: Double, subtitles: Int?,
        tell: @escaping (Event) -> Void
    ) {
        self.player = player
        self.address = address
        self.list = list
        self.cookies = cookies
        self.live = live
        self.subtitles = subtitles
        self.tell = tell
        let settings = URLSessionConfiguration.default
        settings.urlCache = nil
        settings.timeoutIntervalForRequest = 8
        http = URLSession(configuration: settings)
        player.appliesMediaSelectionCriteriaAutomatically = false
        tasks.append(
            Task { [weak self] in
                let start = live || from < 0.5 ? nil : from
                while let self, !Task.isCancelled {
                    await read()
                    if item == nil, received.count > 0 {
                        first = first ?? .now
                        if start == nil ? canStart : canJump { play(from: start) }
                    }
                    if received.ended { return }
                    let pause = item == nil ? 0.2 : live ? 2 : 4
                    try? await Task.sleep(for: .seconds(pause))
                }
            })
    }

    isolated deinit { close() }

    func close() {
        guard !closed else { return }
        closed = true
        tasks.forEach { $0.cancel() }
        http.invalidateAndCancel()
        forgetItem()
        player.pause()
    }

    // MARK: - What the server has

    private func read() async {
        do {
            let (data, response) = try await http.data(from: list)
            guard !Task.isCancelled else { return }
            silent = nil
            if (response as? HTTPURLResponse)?.statusCode == 404 { return tell(.over) }
            if let list = PartList(String(decoding: data, as: UTF8.self)) { received.read(list) }
        } catch {
            silent = silent ?? .now
        }
    }

    // MARK: - The player

    /// Nothing for `from`: where a channel is now.
    private func play(from: Double?) {
        forgetItem()
        base = received.start
        let asset = AVURLAsset(url: address, options: [AVURLAssetHTTPCookiesKey: cookies])
        let item = AVPlayerItem(asset: asset)
        // It asks for a part at a time, so the list goes on changing.
        item.preferredForwardBufferDuration = 30
        item.canUseNetworkResourcesForLiveStreamingWhilePaused = true
        self.item = item
        stale = 0
        still = nil
        wished = from.map { max($0 - base, 0.01) }
        // Without a jump, the player would start near the end.
        if let wished, canJump { jump(item, to: wished) }
        raise()
        listen(to: item)
        player.replaceCurrentItem(with: item)
        if moves { player.playImmediately(atRate: 1) }
    }

    /// The player reads the list again after the length of a part. With no more than that, it would start at once, and
    /// then stand still. Sources that send little at first are not worth a longer wait.
    private var canStart: Bool {
        received.ended || received.end - received.start > received.longest + 1
            || first.map { .now - $0 > .seconds(1.5) } == true
    }

    /// With less than three parts, the player starts at once, but at the beginning. A jump makes it wait until it reads
    /// the list again, which is long.
    private var canJump: Bool { received.count >= 3 || received.ended }

    private func jump(_ item: AVPlayerItem, to seconds: Double) {
        let time = CMTime(seconds: seconds, preferredTimescale: 600)
        item.seek(to: time, toleranceBefore: .zero, toleranceAfter: .zero) { [weak self] _ in
            Task { @MainActor in self?.changed() }
        }
    }

    private func forgetItem() {
        undo.forEach { $0() }
        undo = []
        item = nil
    }

    private func listen(to item: AVPlayerItem) {
        // Called from anywhere, and perhaps too late.
        func here(_ then: @escaping @MainActor (Reel) -> Void) -> @Sendable () -> Void {
            let run = { @MainActor [weak self, weak item] in
                if let self, let item, self.item === item { then(self) }
            }
            return { Task { await run() } }
        }
        func hear(_ name: Notification.Name, _ then: @escaping @MainActor (Reel) -> Void) {
            let run = here(then)
            let token = NotificationCenter.default.addObserver(forName: name, object: item, queue: nil) { _ in run() }
            undo.append { NotificationCenter.default.removeObserver(token) }
        }
        let status = here { reel in
            if item.status == .failed { return reel.fail(item.error) }
            guard item.status == .readyToPlay else { return }
            if let wished = reel.wished, !reel.isThere { reel.jump(item, to: wished) } else { reel.changed() }
        }
        let first = item.observe(\.status) { _, _ in status() }
        let changed = here { $0.changed() }
        let second = player.observe(\.timeControlStatus) { _, _ in changed() }
        undo += [first.invalidate, second.invalidate]
        hear(AVPlayerItem.didPlayToEndTimeNotification) { $0.finish() }
        hear(AVPlayerItem.failedToPlayToEndTimeNotification) { $0.fail(item.error) }
        hear(AVPlayerItem.newErrorLogEntryNotification) { $0.stale += 1 }
        let parts = Task { [weak self] in
            do {
                for try await part in item.metrics(forType: AVMetricHLSMediaSegmentRequestEvent.self) {
                    guard !part.isMapSegment, part.mediaType != .subtitle, let load = part.mediaResourceRequestEvent
                    else { continue }
                    let took = load.responseEndTime.timeIntervalSince(load.requestStartTime)
                    self?.tell(.part(length: part.segmentDuration, took: took))
                }
            } catch {}
        }
        undo.append(parts.cancel)
        show(subtitles: subtitles)
    }

    private func changed() {
        switch player.timeControlStatus {
        case .playing:
            still = nil
            guard isThere else { return }
            wished = nil
            tell(.plays)
        case .waitingToPlayAtSpecifiedRate:
            still = still ?? .now
            tell(.waits)
        case .paused where !moves && item?.status == .readyToPlay && isThere:
            tell(.stands)
        default: break
        }
    }

    /// Where it was asked to start.
    private var isThere: Bool {
        guard let wished, let item else { return true }
        return abs(item.currentTime().seconds - wished) <= 0.5
    }

    private func finish() {
        // A channel that is behind, or a film that comes slowly: more follows.
        if received.ended { tell(.ended) } else { still = still ?? .now }
    }

    private func fail(_ error: (any Error)?) {
        tell(.failed(picture: silent == nil && (error as? AVError).map { Self.ofPicture.contains($0.code) } ?? false))
    }

    private static let ofPicture: Set<AVError.Code> = [
        .decodeFailed, .decoderNotFound, .decoderTemporarilyUnavailable, .fileFormatNotRecognized,
        .undecodableMediaData,
        .contentIsNotAuthorized, .mediaServicesWereReset, .formatUnsupported,
    ]

    /// Regularly, to notice a player that gave up.
    func tick() {
        guard let item, moves else { return still = nil }
        let time = item.currentTime().seconds
        if time != lastTime {
            lastTime = time
            if player.timeControlStatus == .playing {
                still = nil
                revived = 0
            }
            return
        }
        guard let since = still else { return still = .now }
        let waited = ContinuousClock.now - since
        let more = received.end - self.time > 4
        // It has what it needs, or stopped asking for it. Otherwise it may still come.
        let patience: Duration = ahead > 1 || stale > 2 ? .seconds(2) : .seconds(20)
        if ahead > 1 || more, waited > patience {
            revive()
        } else if let silent, .now - silent > .seconds(12), waited > .seconds(12) {
            still = nil
            tell(.failed(picture: false))
        }
    }

    private func revive() {
        revived += 1
        guard revived <= 3 else {
            revived = 0
            return tell(.failed(picture: false))
        }
        play(from: time)
    }

    // MARK: - What a person does

    /// Wished by the person: the player also stops by itself.
    private(set) var moves = true

    func pause() {
        moves = false
        player.pause()
    }

    func resume() {
        moves = true
        if stale > 2, !live { play(from: time) } else { player.play() }
    }

    /// Where the picture is.
    var time: Double {
        guard let seconds = item?.currentTime().seconds, seconds.isFinite else { return base }
        return base + seconds
    }

    /// How many seconds are ready to be watched.
    var ahead: Double {
        guard let item else { return 0 }
        let now = item.currentTime()
        let near = now + CMTime(value: 1, timescale: 5)
        let range = item.loadedTimeRanges.map(\.timeRangeValue).first { $0.start <= near && $0.end > now }
        return range.map { ($0.end - now).seconds } ?? 0
    }

    var waited: Double { still.map { ($0.duration(to: .now)) / .seconds(1) } ?? 0 }

    func seek(to time: Double) {
        guard let item else { return }
        still = nil
        // The player reads the list again after the length of a part. Until then, it does not know what else came.
        let known = item.seekableTimeRanges.last?.timeRangeValue.end.seconds ?? 0
        if !live, time - base + 2 > known, time + 2 < received.end { return play(from: time) }
        jump(item, to: max(time - base, 0.01))
    }

    func seekToLive() {
        item?.seek(to: .positiveInfinity, completionHandler: nil)
    }

    /// The same stream again, for a decoder that broke.
    func again() {
        play(from: live ? nil : time)
    }

    /// The share of the picture to leave free under the subtitles.
    var lift = 0.0 {
        didSet { if lift != oldValue { raise() } }
    }

    private func raise() {
        let place = kCMTextMarkupAttribute_OrthogonalLinePositionPercentageRelativeToWritingDirection as String
        let rule = lift > 0 ? AVTextStyleRule(textMarkupAttributes: [place: (1 - lift) * 100]) : nil
        item?.textStyleRules = rule.map { [$0] }
    }

    func show(subtitles index: Int?) {
        subtitles = index
        guard let item, let asset = item.asset as? AVURLAsset else { return }
        let choosing = Task {
            guard let all = try? await asset.loadMediaSelectionGroup(for: .legible) else { return }
            var option: AVMediaSelectionOption?
            for one in all.options {
                for name in one.commonMetadata where index != nil {
                    if (try? await name.load(.stringValue)) == "\(index!)" { option = one }
                }
            }
            if Task.isCancelled { return }
            item.select(option, in: all)
            // Alone, the player would only read them after all the picture that it already has, many seconds later.
            if option != nil, item.status == .readyToPlay, wished == nil { await item.seek(to: item.currentTime()) }
        }
        undo.append(choosing.cancel)
    }
}
