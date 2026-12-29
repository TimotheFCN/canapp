import AVFoundation
import Observation
import OSLog

/// One stream of the server in the player, or a file of this device. Times are seconds since the beginning of the stream.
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
        /// The server was out of reach for so long that it ended the stream, or will.
        case lost
        /// The player cannot go on. `picture`: because of what it was given.
        case failed(picture: Bool)
        /// A part of this length took so long to come.
        case part(length: Double, took: Double)
    }

    enum Source {
        /// Of all that is in it, and `list` of its picture, which is what counts here.
        case stream(URL, list: URL, cookies: [HTTPCookie])
        /// With its sounds and subtitles in the order that this says.
        case file(URL, Playing)
    }

    /// To find out why a source does not play well: in the Console app, under the ID of this one.
    static let log = Logger(subsystem: Bundle.main.bundleIdentifier ?? "", category: "player")

    private(set) var received = Received()
    let live: Bool
    private let player: AVPlayer
    private let source: Source
    private let http: URLSession
    private let tell: (Event) -> Void
    private var item: AVPlayerItem?
    /// Where the player counts zero.
    private var base = 0.0
    /// Where the player must start, in its own time, until it is there.
    private var wished: Double?
    private var subtitles: Int?
    /// Only a file has all of them.
    private var sound: Int?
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
    /// The last time it did.
    private var heard = ContinuousClock.now
    /// It answers again since then. What the player had asked for before may never come.
    private var back: ContinuousClock.Instant?
    /// The last part did.
    private var arrived: ContinuousClock.Instant?
    /// The player said that it cannot go on.
    private var broken = false
    /// The first part came.
    private var first: ContinuousClock.Instant?
    /// The server has no more. What was received can still be watched.
    private var over = false
    private var closed = false

    init(
        in player: AVPlayer, _ source: Source, live: Bool, from: Double, subtitles: Int?,
        tell: @escaping (Event) -> Void
    ) {
        self.player = player
        self.source = source
        self.live = live
        self.subtitles = subtitles
        self.tell = tell
        let settings = URLSessionConfiguration.default
        settings.urlCache = nil
        settings.timeoutIntervalForRequest = 6
        http = URLSession(configuration: settings)
        player.appliesMediaSelectionCriteriaAutomatically = false
        switch source {
        case .file(_, let playing):
            received = Received(whole: Double(playing.duration ?? 0))
            sound = playing.audioPlaying
            play(from: from)
        case .stream(_, let list, _): follow(list, from: from)
        }
    }

    private func follow(_ list: URL, from: Double) {
        tasks.append(
            Task { [weak self] in
                while let self, !Task.isCancelled {
                    await read(list)
                    if item == nil, received.count > 0 {
                        first = first ?? .now
                        if live ? canStart : canStart(at: from) { play(from: live ? nil : from) }
                    }
                    if over { return }
                    let pause = item == nil ? 0.2 : still != nil || silent != nil ? 1 : live ? 2 : 4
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

    private func read(_ list: URL) async {
        do {
            let (data, response) = try await http.data(from: list)
            guard !Task.isCancelled else { return }
            // Not after one answer that was only late, nor if a part came meanwhile.
            if let silent, .now - silent > .seconds(3), arrived.map({ $0 < silent }) ?? true { back = .now }
            silent = nil
            let away = ContinuousClock.now - heard
            heard = .now
            if (response as? HTTPURLResponse)?.statusCode == 404 {
                over = true
                return tell(away > Self.kept ? .lost : .over)
            }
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
        let item = AVPlayerItem(asset: asset)
        // It asks for a part at a time, so the list goes on changing.
        item.preferredForwardBufferDuration = Self.leastAhead
        item.canUseNetworkResourcesForLiveStreamingWhilePaused = true
        self.item = item
        stale = 0
        still = nil
        back = nil
        broken = false
        wished = from.map { max($0 - base, 0.01) }
        // Without a jump, the player would start near the end.
        if let wished, canJump { jump(item, to: wished) }
        raise()
        listen(to: item)
        guard file != nil else { return begin(item) }
        // It would begin with its first sound.
        let choosing = Task {
            await choose(sound, .audible, in: item)
            if !Task.isCancelled { begin(item) }
        }
        undo.append(choosing.cancel)
    }

    private func begin(_ item: AVPlayerItem) {
        player.replaceCurrentItem(with: item)
        if moves { player.playImmediately(atRate: 1) }
    }

    private var file: Playing? {
        if case .file(_, let playing) = source { playing } else { nil }
    }

    private var asset: AVURLAsset {
        switch source {
        case .stream(let address, _, let cookies):
            AVURLAsset(url: address, options: [AVURLAssetHTTPCookiesKey: cookies])
        case .file(let file, _): AVURLAsset(url: file)
        }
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

    private func canStart(at time: Double) -> Bool { received.ended || canJump && received.end > time + 1 }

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
        hear(AVPlayerItem.newErrorLogEntryNotification) { reel in
            reel.stale += 1
            if reel.stale == Self.mostStale - 3 { reel.stir(item) }
            let error = item.errorLog()?.events.last
            Self.log.info("complains: \(error?.errorStatusCode ?? 0) \(error?.errorComment ?? "") \(error?.uri ?? "")")
        }
        hear(AVPlayerItem.timeJumpedNotification) { reel in Self.log.info("jumped to \(item.currentTime().seconds)") }
        let parts = Task { [weak self] in
            do {
                for try await part in item.metrics(forType: AVMetricHLSMediaSegmentRequestEvent.self) {
                    guard !part.isMapSegment, part.mediaType != .subtitle, let load = part.mediaResourceRequestEvent
                    else { continue }
                    let took = load.responseEndTime.timeIntervalSince(load.requestStartTime)
                    if let size = load.networkTransactionMetrics?.transactionMetrics.last?
                        .countOfResponseBodyBytesReceived
                    {
                        self?.fill(item, size: Double(size), length: part.segmentDuration)
                    }
                    self?.back = nil
                    self?.stale = 0
                    self?.arrived = .now
                    self?.tell(.part(length: part.segmentDuration, took: took))
                }
            } catch {}
        }
        undo.append(parts.cancel)
        show(subtitles: subtitles)
    }

    /// As much as gets a film over a bad moment of a mobile network, and still fits in memory. A channel has no more to
    /// give than what the source sent.
    private func fill(_ item: AVPlayerItem, size: Double, length: Double) {
        guard !live, size > 0, length > 0 else { return }
        item.preferredForwardBufferDuration = max(Self.leastAhead, min(Self.mostAhead, Self.mostBytes * length / size))
    }

    /// The player soon gives up on a list that stays the same, as while a film is paused, and with it goes all that is
    /// ready. One more part makes the list change.
    private func stir(_ item: AVPlayerItem) {
        guard !live, ahead < Self.mostAhead * 2 else { return }
        item.preferredForwardBufferDuration = ahead + received.longest + 1
    }

    /// It gives up after about seven complaints.
    private static let mostStale = 6
    /// Seconds.
    private static let leastAhead = 30.0
    private static let mostAhead = 120.0
    private static let mostBytes = 150_000_000.0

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
        if silent == nil, let error = error as? AVError, Self.ofPicture.contains(error.code) {
            return tell(.failed(picture: true))
        }
        // The network, most often. What was received can still be watched.
        broken = true
    }

    /// The server ends a stream that nobody asked for since a little longer.
    private static let kept = Duration.seconds(60)

    private static let ofPicture: Set<AVError.Code> = [
        .decodeFailed, .decoderNotFound, .decoderTemporarilyUnavailable, .fileFormatNotRecognized,
        .undecodableMediaData,
        .contentIsNotAuthorized, .mediaServicesWereReset, .formatUnsupported,
    ]

    /// Regularly, to notice a player that gave up.
    func tick() {
        guard let item, moves, !over else { return still = nil }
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
        if let silent {
            // Another stream would not come either. The picture goes on when the network is back.
            guard .now - silent > Self.kept, waited > Self.kept else { return }
            still = nil
            return tell(.lost)
        }
        guard ahead > 1 || received.end - self.time > 4 else { return }
        // It stopped asking for more, or asked when nothing passed. Otherwise more is on its way, perhaps slowly, and to
        // ask again would lose what already came.
        let patience = stale >= Self.mostStale || broken ? 2 : back != nil ? 1 : max(20, received.longest * 4)
        if waited > .seconds(patience), arrived.map({ .now - $0 > .seconds(patience) }) ?? true { revive() }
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
        if stale >= Self.mostStale || broken, !live { play(from: time) } else { player.play() }
    }

    /// Where the picture is.
    var time: Double {
        // While it jumps, the player tells where the part begins that it jumps into.
        if let wished, !isThere { return base + wished }
        guard let seconds = item?.currentTime().seconds, seconds.isFinite else { return base }
        return base + seconds
    }

    /// How many seconds are ready to be watched.
    var ahead: Double {
        guard let item else { return 0 }
        let now = CMTime(seconds: time - base, preferredTimescale: 600)
        let near = now + CMTime(value: 1, timescale: 5)
        let range = item.loadedTimeRanges.map(\.timeRangeValue).first { $0.start <= near && $0.end > now }
        return range.map { ($0.end - now).seconds } ?? 0
    }

    /// How long the picture has been waiting for a server that answers. It is asked every second meanwhile, and a request
    /// that nothing answers takes long to fail.
    var waited: Double {
        guard let still, silent == nil, .now - heard < .seconds(4) else { return 0 }
        return max(still, back ?? still).duration(to: .now) / .seconds(1)
    }

    func seek(to time: Double) {
        guard let item else { return }
        still = nil
        // The player reads the list again after the length of a part. Until then, it does not know what else came.
        // A file has it all.
        let known = item.seekableTimeRanges.last?.timeRangeValue.end.seconds ?? 0
        if file == nil, !live, time - base + 2 > known, time + 2 < received.end { return play(from: time) }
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
        guard let item else { return }
        let choosing = Task {
            await choose(index, .legible, in: item)
            // Alone, the player would only read them after all the picture that it already has, many seconds later.
            if index != nil, file == nil, !Task.isCancelled, item.status == .readyToPlay, wished == nil {
                await item.seek(to: item.currentTime())
            }
        }
        undo.append(choosing.cancel)
    }

    /// Only in a file: a stream has one sound.
    func hear(_ index: Int) {
        sound = index
        guard let item else { return }
        undo.append(Task { await choose(index, .audible, in: item) }.cancel)
    }

    private func choose(_ index: Int?, _ what: AVMediaCharacteristic, in item: AVPlayerItem) async {
        guard let all = try? await item.asset.loadMediaSelectionGroup(for: what) else { return }
        var chosen: AVMediaSelectionOption?
        if let file {
            let tracks = what == .audible ? file.audio : file.subtitles
            // The system offers all subtitles a second time, as those that only translate what is foreign.
            let options = all.options.filter { !$0.hasMediaCharacteristic(.containsOnlyForcedSubtitles) }
            chosen = zip(tracks, options).first { $0.0.index == index }?.1
        } else if let index {
            for one in all.options {
                for name in one.commonMetadata where (try? await name.load(.stringValue)) == "\(index)" {
                    chosen = one
                }
            }
        }
        if !Task.isCancelled { item.select(chosen, in: all) }
    }
}
