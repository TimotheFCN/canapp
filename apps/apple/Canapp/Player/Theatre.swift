import AVFoundation
import Observation

/// The one player of the device, for one title after the other in the same picture. It goes on when its page is left for
/// a small picture over the other apps.
@Observable
final class Theatre {
    let player = AVPlayer()
    let session: Session
    let habits = Habits()
    @ObservationIgnored private(set) lazy var picture = PictureView(player: player)
    private(set) var playback: Playback?
    /// Already named, while the keys that change channel are still being pressed.
    private(set) var passing: Channel?
    /// Its page is there.
    var shown = false
    @ObservationIgnored private var stays: Task<Void, Never>?
    @ObservationIgnored private var tasks: [Task<Void, Never>] = []
    @ObservationIgnored private var controls: SystemControls?
    #if os(iOS)
        @ObservationIgnored private(set) lazy var small = SmallPicture(of: self)
    #endif

    private static let staying = Duration.milliseconds(350)

    init(session: Session) {
        self.session = session
        player.preventsDisplaySleepDuringVideoPlayback = true
    }

    private var isSmall: Bool {
        #if os(iOS)
            small.isActive
        #else
            false
        #endif
    }

    // MARK: - What plays

    func watch(_ wanted: Watching) {
        stays?.cancel()
        passing = nil
        playback?.close()
        if controls == nil {
            try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
            try? AVAudioSession.sharedInstance().setActive(true)
            controls = SystemControls(theatre: self)
        }
        playback = Playback(wanted, in: player, session: session, habits: habits)
        look(wanted)
        shown = true
    }

    /// Its page has left the screen. Until then it shows what it did.
    func gone() {
        if !shown, !isSmall { close() }
    }

    func close() {
        stays?.cancel()
        tasks.forEach { $0.cancel() }
        tasks = []
        passing = nil
        controls?.close()
        controls = nil
        playback?.close()
        playback = nil
        player.replaceCurrentItem(with: nil)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    /// The app is not looked at any more. In the background, a stream would be kept from the others.
    func leave() {
        if !isSmall, !player.isExternalPlaybackActive { playback?.leave() }
    }

    func back() {
        #if os(iOS)
            // It got small only because its page went away.
            if shown, isSmall { small.stop() }
        #endif
        playback?.back()
    }

    // MARK: - What is around it

    private var channelsQuery: Query<[Channel]>? {
        guard let title = playback?.wanted.title, title.kind == .live else { return nil }
        return .channels(session.profile.id, title.market ?? session.profile.market, event: title.event)
    }

    /// Those of the country of this one.
    var channels: [Channel] { channelsQuery.flatMap { session.cache[$0].value } ?? [] }

    private func look(_ wanted: Watching) {
        tasks.forEach { $0.cancel() }
        let (cache, profile, id) = (session.cache, session.profile.id, wanted.title.id)
        tasks = [Task { await cache.look(at: .title(profile, id)) }]
        switch wanted.title.kind {
        case .live:
            if let channelsQuery { tasks.append(Task { await cache.look(at: channelsQuery) }) }
            if wanted.title.guide != nil { tasks.append(Task { await cache.look(at: .schedule(profile, id)) }) }
        case .series: tasks.append(Task { await cache.look(at: .episodes(profile, id)) })
        case .movie: break
        }
        tasks.append(
            Task { [weak self, weak playback] in
                for await kept in Observations({ [weak self] in self?.channel?.replayDays ?? 0 }) {
                    playback?.kept = kept
                }
            })
        tasks.append(
            Task { [weak self, weak playback] in
                for await ended in Observations({ [weak playback] in playback?.ended ?? false }) where ended {
                    guard let self else { return }
                    if let following = around?.following {
                        following()
                    } else {
                        #if os(iOS)
                            small.stop()
                        #endif
                        if shown { shown = false } else { close() }
                    }
                    return
                }
            })
    }

    private var channel: Channel? { channels.first { $0.id == playback?.wanted.title.id } }

    /// What plays is on this device, and nothing else can.
    private var isAlone: Bool { session.isAway && playback?.playing?.file != nil }

    /// Without the server, those that are on this device.
    func episodes(of title: Title) -> [EpisodeCard] {
        let known = isAlone ? nil : session.cache[.episodes(session.profile.id, title.id)].value?.episodes
        return known ?? session.downloads.episodes(of: title.id, session.profile.id)
    }

    /// What is around the moment that is watched: its name, its neighbours.
    var around: Around? {
        guard let playback else { return nil }
        let title = playback.wanted.title
        if playback.channel {
            let schedule = title.guide == nil ? nil : session.cache[.schedule(session.profile.id, title.id)].value
            let known = schedule?.programmes ?? [channel?.now, channel?.next].compactMap(\.self)
            return Around(channel: title.name, programmes: known, playback)
        }
        let all = title.kind == .series ? episodes(of: title) : []
        let t = Words(session.profile.language)
        let place = EpisodeCard.Place(season: playback.wanted.season, number: playback.wanted.number)
        guard let index = all.firstIndex(where: { $0.place == place }) else { return Around(name: title.name) }
        let more = [t.place(place), all[index].name].compactMap(\.self).joined(separator: "  ·  ")
        guard index + 1 < all.count else { return Around(name: title.name, more: more) }
        let after = all[index + 1].place
        // Nobody wants to skip one because it is not on this device.
        if isAlone, after != .init(season: place.season, number: place.number + 1),
            after != .init(season: place.season + 1, number: 1)
        {
            return Around(name: title.name, more: more)
        }
        let next = Watching(title: title, season: after.season, number: after.number)
        return Around(name: title.name, more: more) { [weak self] in self?.watch(next) }
    }

    // MARK: - Changing channel

    /// Those one goes through from this one: about the same thing.
    var beside: [Channel] {
        guard let here = passing ?? channel else { return [] }
        return channels.filter { $0.topic == here.topic }
    }

    /// The channel after this one, or before. Who passes by does not ask for its stream.
    func zap(_ by: Int) {
        let same = beside
        let here = passing?.id ?? playback?.wanted.title.id
        guard same.count > 1, let index = same.firstIndex(where: { $0.id == here }) else { return }
        let next = same[(index + by + same.count) % same.count]
        passing = next
        stays?.cancel()
        stays = Task {
            try? await Task.sleep(for: Self.staying)
            if !Task.isCancelled { watch(Watching(title: next.title)) }
        }
    }
}

/// What is around the moment that is watched.
struct Around {
    let name: String
    var more: String?
    var programmes: [Programme] = []
    /// The one that is watched.
    var programme: Programme?
    /// To the start of what is on, or of what was before for who is there already.
    var restart: (() -> Void)?
    /// To what follows, if it can be watched already.
    var following: (() -> Void)?

    init(name: String, more: String? = nil, following: (() -> Void)? = nil) {
        self.name = name
        self.more = more
        self.following = following
    }

    /// A picture can only start a few seconds before what was asked.
    private static let early = 6.0

    init(channel: String, programmes: [Programme], _ playback: Playback) {
        let time = playback.time
        let index = programmes.lastIndex { Double($0.start) <= time + Self.early }
        let programme = index.map { programmes[$0] }.flatMap { time < Double($0.stop) ? $0 : nil }
        name = programme?.title ?? channel
        more = programme == nil ? nil : channel
        self.programme = programme
        self.programmes = programmes
        guard let index else { return }
        if let programme, playback.kept > 0 {
            let before = index > 0 && time - Double(programme.start) < 15 ? programmes[index - 1] : programme
            restart = { playback.seek(to: Double(before.start) + 1) }
        }
        if index + 1 < programmes.count, Double(programmes[index + 1].start) < playback.now {
            let next = Double(programmes[index + 1].start) + 1
            following = { playback.seek(to: next) }
        }
    }
}
