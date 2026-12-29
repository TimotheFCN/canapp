import AVFoundation
import Observation

/// What to watch. `at`: where to start, as in `Request`.
struct Watching: Hashable {
    var title: Title
    var season = 0
    var number = 0
    var at: Int?
    var version: Int?
}

/// Why nothing plays. Without a reason, something went wrong.
struct Trouble: Equatable {
    var why: Refusal?
}

/// What a person chose, or the network imposed, kept from one title to the next while the app runs.
@Observable
final class Habits {
    /// Chosen by the person.
    var quality: Quality?
    var subtitles = Wish.suggested
    /// The most that the network can bring, if it was too slow for more. It is tried again after half an hour.
    @ObservationIgnored var slow: Quality? {
        get { slowSince.map { $0.duration(to: .now) < .seconds(30 * 60) } == true ? slowest : nil }
        set { (slowest, slowSince) = (newValue, .now) }
    }
    @ObservationIgnored private var slowest: Quality?
    @ObservationIgnored private var slowSince: ContinuousClock.Instant?
}

/// Plays one title: asks the server for a stream, moves in it, and gets another one when it fails.
///
/// A moment is, in a film, seconds since the beginning; on a channel, Unix seconds.
@Observable
final class Playback {
    let wanted: Watching
    var channel: Bool { wanted.title.kind == .live }
    /// How many days of the channel the source keeps.
    var kept = 0

    private(set) var playing: Playing?
    private(set) var trouble: Trouble?
    private(set) var waiting = true
    /// Wished by the person, never what the player does while it changes stream.
    private(set) var paused = false
    private(set) var ended = false
    /// The moment of the picture.
    private(set) var time: Double
    /// A channel went back to live, because what was asked was not kept.
    private(set) var missed = false
    /// On a channel: the stream of what is on now, even if a person went back in it a little.
    private(set) var live: Bool
    /// There was a first picture.
    private(set) var begun = false

    @ObservationIgnored private let player: AVPlayer
    @ObservationIgnored private let session: Session
    @ObservationIgnored private let habits: Habits
    @ObservationIgnored private var reel: Reel?
    @ObservationIgnored private var slowness = Slowness(now: 0)
    /// The request on its way, or the wait for the end of what is still showing.
    @ObservationIgnored private var work: Task<Void, Never>?
    @ObservationIgnored private var ticks: Task<Void, Never>?
    /// The picture stands still until the new stream is there.
    @ObservationIgnored private var moving = true
    /// The new stream was not played yet.
    @ObservationIgnored private var starting = false
    /// Where the presses on a button lead, until they are over.
    @ObservationIgnored private var going: (from: Double, to: Double, soon: Task<Void, Never>)?
    /// Live: the moment at which the stream starts.
    @ObservationIgnored private var zero: Double?
    /// Live: how far behind the player starts. Sources first send what they have.
    @ObservationIgnored private var behind = 0.0
    /// Live: where the player was at first, until how far behind it stays is known.
    @ObservationIgnored private var settling: Double?
    /// How long a channel takes to arrive, once the server knows.
    @ObservationIgnored private var delay = 0.0
    @ObservationIgnored private var failures = 0
    /// Versions that failed here, or that the person set aside.
    @ObservationIgnored private var avoid: Set<Int> = []
    /// The language chosen by the person.
    @ObservationIgnored private var sound: String?
    @ObservationIgnored private var saved = -1
    @ObservationIgnored private var left = false

    private static let tick = Duration.milliseconds(250)
    /// Sources write what they keep of a channel a little late.
    private static let keptAfter = 40.0
    /// On a channel, a source that kept nothing for so long is left for live.
    private static let nothingFor = 15 * 60.0
    /// Seconds, and the most that is still called live.
    private static let settles = 8.0
    private static let mostBehind = 40.0
    /// Not live any more, on top of what the player keeps ready.
    private static let late = 8.0
    private static let mostFailures = 5
    /// Between two whole pictures.
    private static let mostBefore = 20.0
    private static let presses = Duration.milliseconds(400)
    private static let missedFor = Duration.seconds(10)

    init(_ wanted: Watching, in player: AVPlayer, session: Session, habits: Habits) {
        self.wanted = wanted
        self.player = player
        self.session = session
        self.habits = habits
        let live = wanted.title.kind == .live && wanted.at == nil
        self.live = live
        time = wanted.at.map(Double.init) ?? (live ? Clock.present : 0)
        load(wanted.at.map(Double.init))
        ticks = Task { [weak self] in
            var count = 0
            while !Task.isCancelled {
                try? await Task.sleep(for: Self.tick)
                count += 1
                self?.tick(count)
            }
        }
    }

    private func tick(_ count: Int) {
        guard !left else { return }
        reel?.tick()
        if live, !moving { place() }
        if !changing, !paused, going == nil {
            time = position
            if live { settle() }
        }
        if let reel, !paused, !starting, reel.received.end - reel.time > 4,
            slowness.waits(for: reel.waited, longest: reel.received.longest)
        {
            ease()
        }
        if count % 40 == 0 { save() }
        if count % 240 == 0, player.timeControlStatus == .playing { failures = 0 }
    }

    /// The end of what is received is the present, or was a moment ago: the quickest answers tell best.
    private func place() {
        guard let reel, reel.received.count > 0 else { return }
        let new = Clock.present - reel.received.end
        if zero.map({ new < $0 || new > $0 + 8 }) ?? true { zero = new }
    }

    private func settle() {
        guard let from = settling, let reel else { return }
        behind = min(now - time, Self.mostBehind)
        if reel.time - from > Self.settles { settling = nil }
    }

    /// This title is left: the server ends the stream.
    func close() {
        leave()
        ticks?.cancel()
    }

    /// Nobody looks: nothing is kept open meanwhile.
    func leave() {
        guard !left else { return }
        time = position
        left = true
        going?.soon.cancel()
        going = nil
        work?.cancel()
        save(over: true)
        moving = true
        reel?.close()
        reel = nil
        if let playing { stop(playing) }
    }

    /// They look again.
    func back() {
        guard left else { return }
        left = false
        load(live ? nil : time)
    }

    private func stop(_ playing: Playing) {
        if playing.file != nil { return }
        // The server notices by itself if this does not reach it.
        let server = session.server
        Task { try? await server.send(.stop(id: playing.id)) }
    }

    /// Remembers how far this person got in a film or an episode.
    private func save(over: Bool = false) {
        guard let playing, let length = playing.duration, !moving else { return }
        let at = Int(position)
        guard at >= 15 else { return }
        let session = session
        let (profile, title) = (session.profile.id, wanted.title.id)
        guard at != saved else {
            if over { session.personalChanged() }
            return
        }
        saved = at
        let watch = Watch(duration: length, number: wanted.number, position: min(at, length), season: wanted.season)
        session.downloads.saw(watch, profile, title)
        // It is told later.
        if session.isAway, playing.file != nil { return }
        let progress = Progress(
            duration: length, number: watch.number, position: watch.position, season: watch.season,
            profile: profile, title: title, version: playing.version)
        Task {
            // If it fails, the next one follows.
            if (try? await session.server.send(.progress(progress))) != nil {
                session.downloads.isKnown(watch, profile, title)
            }
            if over { session.personalChanged() }
        }
    }

    // MARK: - Moments

    /// On a channel: the moment of what arrives live now.
    var now: Double { Clock.present - delay }

    /// Whether someone at this moment watches live, as far as a player can.
    func isLive(_ at: Double) -> Bool { channel && live && now - at < Self.late + max(behind, 5) }

    /// The player has no picture of its own yet, or not the right one.
    private var changing: Bool { moving || starting }

    /// The moment at which the stream starts.
    private var origin: Double {
        if let at = playing?.at { return at }
        return channel ? (zero ?? Clock.present - (reel?.time ?? 0)) - delay : 0
    }

    var position: Double {
        if let going { return going.to }
        guard !changing, let reel else { return time }
        let at = origin + reel.time
        return channel ? min(at, now) : at
    }

    /// The first moment that can be watched.
    var oldest: Double {
        guard channel else { return 0 }
        if kept > 0 { return now - Double(kept) * 86_400 + 300 }
        guard !moving, let reel else { return now }
        return origin + reel.received.start + 1
    }

    /// The last one, apart from the live stream.
    private var newest: Double {
        channel ? min(now, Clock.present - Self.keptAfter) : (playing?.duration.map(Double.init) ?? .infinity) - 3
    }

    /// How far what was received goes.
    var ready: Double { moving ? time : origin + (reel?.received.end ?? 0) }

    /// What to ask for to go on from there with another stream: who watches live stays there, and who does not is never
    /// brought there.
    private func from(_ at: Double) -> Double? { channel && (kept == 0 || isLive(at)) ? nil : min(at, newest) }

    // MARK: - Streams

    /// The delay that was believed, if this moment was counted back from live, not chosen by its time.
    private func countedBack(_ at: Double?) -> Double? { at != nil && live ? delay : nil }

    private func ask(
        _ at: Double?, countedBack: Double?, audio: Int? = nil, before: Double? = nil
    ) async -> Result<Playing, Failure> {
        if let mine = downloaded(at) { return .success(mine) }
        Reel.log.info("asks for a stream from \(at ?? 0), without \(self.avoid.count) versions")
        let title = wanted.title
        let request = Request(
            at: at.map { Int($0) },
            audio: audio,
            avoid: Array(avoid),
            before: before,
            codecs: ThisDevice.codecs,
            delay: countedBack,
            number: title.kind == .series ? wanted.number : nil,
            player: Settings.player,
            profile: session.profile.id,
            quality: habits.quality,
            screen: .lowest(ThisDevice.screen, habits.slow),
            season: title.kind == .series ? wanted.season : nil,
            sound: sound,
            title: title.id,
            version: wanted.version
        )
        // Not cancelled with who waits: a stream that nobody wants any more must be ended.
        let server = session.server
        let asked = Task { () -> Result<Playing, Failure> in
            do {
                return .success(try await server.ask(.play(request)))
            } catch {
                let body = (error as? Refused)?.body
                return .failure(Failure(why: body.flatMap { try? JSONDecoder().decode(Refusal.self, from: $0) }))
            }
        }
        let answer = await asked.value
        if Task.isCancelled, let playing = try? answer.get() { stop(playing) }
        return answer
    }

    /// Nothing if it is not on this device, or does not play there.
    private func downloaded(_ at: Double?) -> Playing? {
        guard !channel, var mine = session.downloads.playing(session.profile.id, wanted), !avoid.contains(mine.version)
        else { return nil }
        mine.from = at ?? 0
        if let sound, let same = mine.audio.first(where: { $0.language == sound }) { mine.audioPlaying = same.index }
        return mine
    }

    private struct Failure: Error {
        let why: Refusal?
    }

    /// Plays from there: by default from the beginning, or a channel live. Who goes back on a channel says what was
    /// watched before.
    private func start(_ at: Double?, audio: Int? = nil, before: Double? = nil) {
        paused = false
        load(at, audio: audio, before: before)
    }

    /// The same, for who paused and did not ask to go on.
    private func load(_ at: Double?, audio: Int? = nil, before: Double? = nil) {
        going?.soon.cancel()
        going = nil
        moving = true
        // The old picture stays where it is while the new one is on its way.
        reel?.close()
        waiting = true
        trouble = nil
        missed = false
        ended = false
        let counted = countedBack(at)
        live = channel && at == nil
        time = at ?? (channel ? now : 0)
        work?.cancel()
        work = Task {
            let answer = await ask(at, countedBack: counted, audio: audio, before: before)
            if Task.isCancelled { return }
            switch answer {
            case .success(let playing): show(playing, at: at)
            // Nothing was kept until now.
            case .failure(let failure):
                if failure.why == .noReplay, let at, at > now - Self.nothingFor {
                    insteadLive()
                } else {
                    trouble = Trouble(why: failure.why)
                }
            }
        }
    }

    private func insteadLive() {
        load(nil)
        missed = true
        Task {
            try? await Task.sleep(for: Self.missedFor)
            missed = false
        }
    }

    /// `at`: the moment to go on from. A stream can only start where a whole picture is, often a few seconds before.
    private func show(_ playing: Playing, at: Double?) {
        delay = playing.delay ?? delay
        self.playing = playing
        live = channel && playing.at == nil
        zero = nil
        behind = 0
        settling = live ? 0 : nil
        slowness = Slowness(now: Self.clock)
        moving = false
        starting = true
        reel?.close()
        var from = playing.from
        // Unless nothing was kept there.
        if let at, let start = playing.at, 0..<Self.mostBefore ~= at - start - from { from = at - start }
        Reel.log.info("version \(playing.version) from \(playing.at ?? 0) + \(from)")
        let reel = Reel(
            in: player, playing.file.map { .file($0, playing) } ?? stream(playing), live: live, from: from,
            subtitles: playing.subtitles(for: habits.subtitles)
        ) { [weak self] in self?.heard($0) }
        reel.lift = lift
        if paused { reel.pause() }
        self.reel = reel
    }

    private func stream(_ playing: Playing) -> Reel.Source {
        let list = session.server.url(playing.address)
        let all = playing.subtitles.isEmpty ? list : list.deletingLastPathComponent().appending(path: "main.m3u8")
        return .stream(all, list: list, cookies: session.server.cookies)
    }

    private static var clock: Double { ProcessInfo.processInfo.systemUptime }

    private func heard(_ event: Reel.Event) {
        let at = channel ? reel?.time ?? 0 : origin + (reel?.time ?? 0)
        Reel.log.info("\(String(describing: event)) at \(at), \(self.reel?.ahead ?? 0) ready")
        guard !moving, !left else { return }
        switch event {
        case .plays, .stands:
            waiting = false
            begun = true
            guard starting else { return }
            starting = false
            slowness.jumped(now: Self.clock)
            // The stream can start a little before what was asked.
            time = position
        case .waits:
            // The player says it several times for one stop.
            if !starting, !paused, !waiting, slowness.stopped(now: Self.clock) { ease() }
            waiting = true
        case .ended: over()
        // What was received can still be watched while another stream is asked for.
        case .over: repair(picture: false)
        case .lost: load(from(position))
        case .failed(let picture):
            waiting = !paused
            repair(picture: picture)
        case .part(let length, let took):
            if slowness.received(length: length, took: took, ahead: reel?.ahead ?? 0) { ease() }
        }
    }

    private func over() {
        guard channel else {
            time = position
            ended = true
            return
        }
        // What is kept ends just before the present, after three hours, or where the channel was started again. The
        // next file starts at a whole minute.
        let at = (position / 60).rounded(.up) * 60
        load(at <= newest ? at : nil)
    }

    private func repair(picture: Bool) {
        // Another stream may be on its way.
        guard let playing, !moving, !replacing else { return }
        failures += 1
        guard failures <= Self.mostFailures else {
            reel?.close()
            trouble = Trouble(why: picture ? .unsupported : .unreachable)
            return
        }
        // What was received is still good for a new decoder, once.
        if picture, failures == 1 { return reel?.again() ?? () }
        // The decoder can also break by itself, whatever it is given.
        if !picture || failures > 3 { avoid.insert(playing.version) }
        if picture { load(from(position)) } else { replace() }
    }

    /// The network is too slow for this stream: a lower quality, unless a person chose this one.
    private func ease() {
        guard let playing, !moving, habits.quality == nil, wanted.version == nil,
            let most = playing.quality.below(in: playing.qualities)
        else { return }
        Reel.log.info("too slow for \(playing.quality.rawValue)")
        habits.slow = most
        // Without a picture yet, there is nothing to go on from.
        if starting { load(from(position)) } else { replace() }
    }

    @ObservationIgnored private var replacing = false

    /// Gets another stream while what was received is still showing, and changes when that is over.
    private func replace() {
        guard let reel else { return }
        work?.cancel()
        replacing = true
        work = Task {
            defer { replacing = false }
            let next = from(max(0, origin + reel.time + reel.ahead - 1))
            let new = try? await ask(next, countedBack: countedBack(next)).get()
            // Perhaps it was only a bad moment: once more, when nothing is left. A live channel is behind already, so
            // it changes at once.
            let until = new.map { new in new.at.map { $0 + new.from - origin } ?? 0 } ?? .infinity
            while !Task.isCancelled, reel.time < until, reel.ahead > 0.3 {
                try? await Task.sleep(for: .milliseconds(100))
            }
            if Task.isCancelled {
                if let new { stop(new) }
                return
            }
            let at = origin + reel.time
            if let new { show(new, at: new.at == nil ? nil : at) } else { load(from(at)) }
        }
    }

    // MARK: - What a person does

    private func isReceived(_ moment: Double) -> Bool {
        guard !moving, let reel else { return false }
        return reel.received.range.contains(moment - origin)
    }

    /// Moves inside what was received, or asks for a stream from there, and plays. Close to the present is not live:
    /// that is `toLive`.
    func seek(to: Double) {
        let before = going?.from ?? position
        going?.soon.cancel()
        going = nil
        let moment = max(min(to, channel ? now : newest), oldest)
        if isReceived(moment) {
            move(to: moment)
        } else if channel, kept == 0 || (live && moment > position) {
            // Between what was received and the present, there is nothing.
            toLive()
        } else {
            start(min(moment, newest), audio: playing?.audioPlaying, before: channel && to < before ? before : nil)
        }
    }

    /// A few seconds back or forward. `more`: others follow at once, because the key is held.
    func jump(_ by: Double, more: Bool = false) {
        let here = position
        let past = channel && !live
        // The step after the last one that is kept.
        if past, by > 0, here > newest - 2 { return toLive() }
        let to = max(min(here + by, channel && !past ? now : newest), oldest)
        if !more, isReceived(to) || (channel && !past && by > 0) { return seek(to: to) }
        // Several presses in a row are one jump.
        going?.soon.cancel()
        let stood = paused
        let soon = Task {
            try? await Task.sleep(for: Self.presses)
            if Task.isCancelled { return }
            // To jump is to go on watching, unless it was paused since.
            let pausedSince = paused && !stood
            seek(to: to)
            if pausedSince { pause() }
        }
        going = (going?.from ?? here, to, soon)
        time = to
    }

    private func move(to moment: Double) {
        settling = nil
        ended = false
        slowness.jumped(now: Self.clock)
        reel?.seek(to: moment - origin)
        time = moment
        play()
    }

    func play() {
        paused = false
        reel?.resume()
    }

    func pause() {
        paused = true
        settling = nil
        reel?.pause()
    }

    func toggle() {
        if paused { play() } else { pause() }
    }

    func toLive() {
        going?.soon.cancel()
        going = nil
        guard live, !moving, let reel else { return start(nil) }
        reel.seekToLive()
        slowness.jumped(now: Self.clock)
        play()
    }

    /// After trouble: the same again.
    func retry() {
        failures = 0
        start(live ? nil : time)
    }

    var quality: Quality? { habits.quality }

    func choose(quality: Quality?) {
        let changes = quality != habits.quality && quality != playing?.quality
        habits.quality = quality
        if changes { load(from(position)) }
    }

    /// For who sees something else than what should be on: another version of the same quality, in turn. It stays while
    /// this channel is watched.
    func chooseOther() {
        guard let playing else { return }
        avoid.insert(playing.version)
        // All were seen: again from the first one.
        if avoid.isSuperset(of: playing.versions) {
            avoid = avoid.subtracting(playing.versions).union([playing.version])
        }
        load(from(position))
    }

    func choose(sound index: Int) {
        guard let playing, index != playing.audioPlaying else { return }
        sound = playing.audio.first { $0.index == index }?.language
        if playing.file != nil {
            self.playing?.audioPlaying = index
            return reel?.hear(index) ?? ()
        }
        load(from(position), audio: index)
    }

    /// The share of the picture that is not free for subtitles.
    @ObservationIgnored var lift = 0.0 { didSet { reel?.lift = lift } }

    /// What is read.
    var subtitles: Int? { playing?.subtitles(for: habits.subtitles) }

    func choose(subtitles index: Int?) {
        guard let playing else { return }
        habits.subtitles = playing.subtitles.first { $0.index == index }.map(Wish.like) ?? .off
        reel?.show(subtitles: index)
    }

    /// The complete ones in the person's language, which this version does not have.
    func chooseSubtitles(in quality: Quality) {
        habits.subtitles = .like(Track(index: 0, language: session.profile.language, purpose: .everything))
        choose(quality: quality)
    }
}
