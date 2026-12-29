import Foundation

nonisolated extension Watch {
    /// Only the credits are left.
    var finished: Bool { duration > 0 && Double(position) >= Double(duration) * 0.93 }
    var share: Double { finished ? 1 : Double(position) / Double(max(duration, 1)) }
    var minutesLeft: Int { (duration - position + 59) / 60 }
}

nonisolated extension EpisodeCard {
    struct Place: Hashable, Comparable {
        var season: Int
        var number: Int

        static func < (a: Self, b: Self) -> Bool { (a.season, a.number) < (b.season, b.number) }
    }

    var place: Place { Place(season: season, number: number) }
}

nonisolated extension Watch {
    var place: EpisodeCard.Place { .init(season: season, number: number) }
}

/// The episode someone should press "Watch" for, and where to start in it.
nonisolated func upNext(_ episodes: [EpisodeCard], watched: [Watch]) -> (episode: EpisodeCard, at: Int)? {
    let seen = Dictionary(watched.map { ($0.place, $0) }) { _, last in last }
    if let last = episodes.lastIndex(where: { seen[$0.place] != nil }) {
        if let watch = seen[episodes[last].place], !watch.finished { return (episodes[last], watch.position) }
        if last + 1 < episodes.count { return (episodes[last + 1], 0) }
    }
    // Extras are not where a series starts, and after its end it starts again.
    return (episodes.first { $0.season > 0 } ?? episodes.first).map { ($0, 0) }
}

/// Extras last.
nonisolated func seasons(of episodes: [EpisodeCard]) -> [Int] {
    Set(episodes.map(\.season)).sorted { ($0 == 0 ? .max : $0) < ($1 == 0 ? .max : $1) }
}

nonisolated extension Programme {
    enum When { case over, on, coming }

    func when(_ now: Double) -> When { Double(start) > now ? .coming : now < Double(stop) ? .on : .over }

    /// Whether its channel, which keeps some days, still has its beginning.
    func kept(days: Int, _ now: Double) -> Bool { Double(start) <= now && Double(start) > now - Double(days) * 86_400 }

    func share(_ now: Double) -> Double { (now - Double(start)) / Double(max(stop - start, 1)) }
}

nonisolated extension Title: Identifiable {}
nonisolated extension Platform: Identifiable {}
nonisolated extension Profile: Identifiable {}
nonisolated extension Version: Identifiable {}
nonisolated extension Channel: Identifiable { var id: String { title.id } }
nonisolated extension Resume: Identifiable { var id: String { title.id } }
nonisolated extension Featured: Identifiable { var id: String { title.id } }
nonisolated extension Programme: Identifiable { var id: String { "\(guide) \(start)" } }
nonisolated extension Showing: Identifiable { var id: String { "\(channel.id) \(programme.id)" } }
nonisolated extension EpisodeCard: Identifiable { var id: Place { place } }
