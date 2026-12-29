import Foundation
import Observation

/// A film or an episode on this device, or on its way to it, with what shows it when the server is out of reach.
nonisolated struct Saved: Codable, Hashable, Identifiable, Sendable {
    /// `Download.id`.
    let id: String
    /// The address of the server.
    let server: URL
    let profile: Int
    let title: Title
    /// Nothing for a film.
    let episode: EpisodeCard?
    let minutes: Int?
    let version: Int
    let quality: Quality
    /// `Version.weight`.
    var weight: Int?
    /// In Unix seconds.
    let added: Int
    var watched: Watch?
    /// When, until the server knows.
    var seen: Int?

    var place: EpisodeCard.Place { episode?.place ?? .init(season: 0, number: 0) }

    /// Its files. The first two come from the server when it is ready.
    static let film = "film.mp4"
    static let playing = "playing.json"
    static let poster = "poster.jpg"
    static let still = "still.jpg"
    fileprivate static let about = "about.json"

    /// Of the title, and of the episode.
    var poster: String? { picture(Self.poster) ?? title.image }
    var still: String? { picture(Self.still) ?? episode?.image ?? title.wide }

    private func picture(_ name: String) -> String? {
        Disk.has(id, name) ? Disk.file(id, name).absoluteString : nil
    }
}

/// What the people of this device keep on it. The server says what they may keep, and how far it is with the rest.
@Observable
final class Downloads {
    enum Stage: Hashable {
        /// For its turn, or for a stream that nobody watches.
        case waiting
        /// From 0 to 1: first to the server, then to this device.
        case coming(Double)
        case ready
        /// The server has no room.
        case full
        /// This device has none.
        case cramped
        case unavailable
    }

    private(set) var all: [Saved] = []
    /// The sizes of those that can be watched, in bytes.
    private var ready: [String: Int] = [:]
    /// What the server said last.
    private var told: [String: Download] = [:]
    /// How much of a film has come from the server.
    private var came: [String: Double] = [:]
    /// Too large for what is free here.
    private var cramped: Set<String> = []
    @ObservationIgnored private var carrier: (any Carrier)?
    /// Nothing until the system said what is on its way.
    @ObservationIgnored private var carried: Set<String>?
    /// Something new is being asked for: what the server says meanwhile is out of date.
    @ObservationIgnored private var asking = 0
    @ObservationIgnored var server: Server?

    /// Takes up what an earlier run of the app left.
    func begin(with carrier: (@escaping Courier.Tell) -> any Carrier = Courier.init) {
        self.carrier = carrier { [weak self] in self?.hear($0) }
        let folders = try? FileManager.default.contentsOfDirectory(at: Disk.root, includingPropertiesForKeys: nil)
        for folder in folders ?? [] {
            let about = try? Data(contentsOf: folder.appending(path: Saved.about))
            if let one = about.flatMap({ try? JSONDecoder().decode(Saved.self, from: $0) }) {
                all.append(one)
                arrive(one.id)
            } else {
                try? FileManager.default.removeItem(at: folder)
            }
        }
        all.sort { $0.added < $1.added }
        Task { [self] in carried = await self.carrier?.carried() }
    }

    // MARK: - What is there

    /// Those of a person on the present server.
    func of(_ profile: Int) -> [Saved] {
        all.filter { $0.profile == profile && $0.server == server?.address }
    }

    func one(_ profile: Int, _ title: String, _ place: EpisodeCard.Place = .init(season: 0, number: 0)) -> Saved? {
        of(profile).first { $0.title.id == title && $0.place == place }
    }

    /// Those that can be watched, in their order.
    func episodes(of title: String, _ profile: Int) -> [EpisodeCard] {
        of(profile).filter { $0.title.id == title && ready[$0.id] != nil }
            .compactMap { one in
                var episode = one.episode
                episode?.image = one.still
                return episode
            }
            .sorted { $0.place < $1.place }
    }

    /// Those that can be watched.
    func ready(_ profile: Int) -> [Saved] { of(profile).filter { ready[$0.id] != nil } }

    var isEmpty: Bool { all.allSatisfy { $0.server != server?.address } }

    /// How many are not here yet.
    func coming(for profile: Int) -> Int { of(profile).count { ready[$0.id] == nil } }

    /// In bytes, as far as one can know.
    func size(_ one: Saved) -> Int? {
        ready[one.id] ?? told[one.id]?.size ?? one.weight.flatMap { bytes($0, minutes: one.minutes) }
    }

    func size(_ ones: [Saved]) -> Int { ones.compactMap(size).reduce(0, +) }

    /// Of what is here, whoever keeps it.
    var used: Int { ready.values.reduce(0, +) }

    /// Of what is still to come.
    var expected: Int { size(all.filter { ready[$0.id] == nil }) }

    func stage(_ one: Saved) -> Stage {
        if ready[one.id] != nil { return .ready }
        if cramped.contains(one.id) { return .cramped }
        guard let told = told[one.id] else { return .waiting }
        return switch told.state {
        case .waiting: .waiting
        case .fetching: .coming(told.share / 2)
        case .preparing: .coming(0.5)
        case .ready, .received: .coming(0.5 + (came[one.id] ?? 0) / 2)
        case .full: .full
        case .unavailable: .unavailable
        }
    }

    /// The same as the server would answer, for what is on this device.
    func playing(_ profile: Int, _ wanted: Watching) -> Playing? {
        let place = EpisodeCard.Place(season: wanted.season, number: wanted.number)
        guard let one = one(profile, wanted.title.id, place), ready[one.id] != nil,
            wanted.version == nil || wanted.version == one.version,
            let data = try? Data(contentsOf: Disk.file(one.id, Saved.playing)),
            var playing = try? JSONDecoder().decode(Playing.self, from: data)
        else { return nil }
        playing.address = Disk.file(one.id, Saved.film).absoluteString
        return playing
    }

    // MARK: - What a person does

    /// `episodes`: of one season. False if the server has nothing to offer.
    func keep(
        _ title: Title, _ episodes: [EpisodeCard] = [], version: Int, weight: Int? = nil, minutes: Int? = nil,
        for profile: Int
    ) async throws -> Bool {
        guard let server else { return false }
        asking += 1
        defer { asking -= 1 }
        let new = NewDownload(
            numbers: episodes.map(\.number), player: Settings.player, profile: profile, season: episodes.first?.season,
            title: title.id, version: version)
        let answer = try await server.ask(.download(new))
        for download in answer {
            let place = EpisodeCard.Place(season: download.season, number: download.number)
            if let old = one(profile, title.id, place) {
                if old.id == download.id {
                    told[old.id] = download
                    continue
                }
                forget(old)
            }
            let episode = episodes.first { $0.place == place }
            let one = Saved(
                id: download.id, server: server.address, profile: profile, title: title, episode: episode,
                minutes: episode?.minutes ?? minutes, version: download.version, quality: download.quality,
                weight: weight, added: Int(Clock.present), watched: download.watched)
            try FileManager.default.createDirectory(at: Disk.folder(one.id), withIntermediateDirectories: true)
            all.append(one)
            write(one)
            told[one.id] = download
            picture(one)
        }
        fill()
        return !answer.isEmpty
    }

    /// For what the server gave up.
    func again(_ one: Saved) async throws {
        _ = try await keep(
            one.title, one.episode.map { [$0] } ?? [], version: one.version, weight: one.weight,
            minutes: one.minutes, for: one.profile)
    }

    func remove(_ ones: [Saved]) {
        for one in ones {
            forget(one)
            // If it does not hear it now, it will be told when it next lists this one.
            Task { [server] in _ = try? await server?.send(.removeDownload(id: one.id)) }
        }
    }

    /// Nobody is signed in on this server any more.
    func clear() {
        for one in all where one.server == server?.address { forget(one) }
    }

    /// Moves what is on its way to the networks it may use now.
    func changeNetworks() {
        Task {
            await carrier?.putDown()
            fill()
        }
    }

    /// How far they got in something of this device.
    func saw(_ watch: Watch, _ profile: Int, _ title: String) {
        change(one(profile, title, watch.place)?.id) { ($0.watched, $0.seen) = (watch, Int(Clock.present)) }
    }

    func isKnown(_ watch: Watch, _ profile: Int, _ title: String) {
        guard let one = one(profile, title, watch.place), one.watched == watch else { return }
        change(one.id) { $0.seen = nil }
    }

    private func change(_ id: String?, _ change: (inout Saved) -> Void) {
        guard let index = all.firstIndex(where: { $0.id == id }) else { return }
        var one = all[index]
        change(&one)
        guard one != all[index] else { return }
        all[index] = one
        write(one)
    }

    private func write(_ one: Saved) {
        try? JSONEncoder().encode(one).write(to: Disk.file(one.id, Saved.about), options: .atomic)
    }

    private func forget(_ one: Saved) {
        all.removeAll { $0.id == one.id }
        (ready[one.id], told[one.id], came[one.id]) = (nil, nil, nil)
        cramped.remove(one.id)
        try? FileManager.default.removeItem(at: Disk.folder(one.id))
        Task { await carrier?.drop(one.id) }
    }

    // MARK: - The server

    /// Tells the server what arrived and what was watched without it, and hears what this person may keep.
    func agree(for profile: Int) async throws {
        guard let server else { return }
        for one in of(profile) {
            guard let watch = one.watched, let seen = one.seen else { continue }
            let progress = Progress(
                duration: watch.duration, number: watch.number, position: watch.position, season: watch.season,
                profile: profile, seen: seen, title: one.title.id, version: one.version)
            try await server.send(.progress(progress))
            isKnown(watch, profile, one.title.id)
        }
        let known = of(profile)
        let busy = asking > 0
        let received = known.map(\.id).filter { ready[$0] != nil && told[$0]?.state != .received }
        let mine = OnDevice(player: Settings.player, profile: profile, received: received)
        let answer = try await server.ask(.kept(mine))
        guard !busy, asking == 0 else { return }
        for one in known where !answer.contains(where: { $0.id == one.id }) { forget(one) }
        for download in answer {
            guard let one = all.first(where: { $0.id == download.id }) else {
                // Removed while the server was out of reach.
                try await server.send(.removeDownload(id: download.id))
                continue
            }
            if told[one.id] != download { told[one.id] = download }
            if one.seen == nil { change(one.id) { $0.watched = download.watched } }
        }
        fill()
    }

    /// Has the system get what is missing.
    private func fill() {
        guard let server, let carried else { return }
        lazy var free = Disk.free
        for one in all where one.server == server.address && ready[one.id] == nil {
            guard let told = told[one.id], told.state != .unavailable else { continue }
            if let size = told.size, !carried.contains("\(one.id)/\(Saved.film)") {
                guard size < free else {
                    cramped.insert(one.id)
                    continue
                }
                cramped.remove(one.id)
            }
            for name in [Saved.playing, Saved.film] where !Disk.has(one.id, name) {
                let parcel = "\(one.id)/\(name)"
                guard !carried.contains(parcel) else { continue }
                var request = URLRequest(url: server.url("/api/downloads/\(parcel)"))
                HTTPCookie.requestHeaderFields(with: server.cookies).forEach {
                    request.setValue($1, forHTTPHeaderField: $0)
                }
                self.carried?.insert(parcel)
                carrier?.carry(parcel, request, anywhere: !Settings.wifiOnly)
            }
        }
    }

    private func picture(_ one: Saved) {
        for (name, address) in [(Saved.poster, one.title.image), (Saved.still, one.episode?.image ?? one.title.wide)] {
            guard let url = Width.middle.of(address), !Disk.has(one.id, name) else { continue }
            Task {
                guard let (data, response) = try? await URLSession.shared.data(from: url),
                    (response as? HTTPURLResponse)?.statusCode == 200
                else { return }
                // Nothing if its folder is gone.
                try? data.write(to: Disk.file(one.id, name))
            }
        }
    }

    // MARK: - The files

    private func hear(_ news: Courier.News) {
        switch news {
        case .came(let id, let share): came[id] = share
        case .arrived(let id): arrive(id)
        case .over(let parcel): carried?.remove(parcel)
        case .told(let session):
            Task {
                // The server keeps its own file until it knows.
                for profile in Set(all.map(\.profile)) { try? await agree(for: profile) }
                Courier.done.removeValue(forKey: session)?()
            }
        }
    }

    private func arrive(_ id: String) {
        guard Disk.has(id, Saved.playing), let size = Disk.size(id, Saved.film) else { return }
        ready[id] = size
        // They may not have come the first time.
        if let one = all.first(where: { $0.id == id }) { picture(one) }
    }
}

/// What a film of so many kilobits a second takes.
nonisolated func bytes(_ kbps: Int, minutes: Int?) -> Int? {
    minutes.flatMap { $0 > 0 ? kbps * 1000 / 8 * $0 * 60 : nil }
}
