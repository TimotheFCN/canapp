/// All that the pages ask, in one place.
extension Query where Value == DoorView {
    static var door: Self { Self(about: .door, call: .door()) }
}

extension Query where Value == [Profile] {
    static var profiles: Self { Self(about: .profiles, call: .profiles()) }
}

extension Query where Value == [Group] {
    static var markets: Self { Self(about: .markets, call: .markets()) }

    static func genres(_ profile: Int, _ kind: Kind) -> Self {
        Self(about: .genres, call: .genres(profile: profile, kind: kind))
    }
}

extension Query where Value == Home {
    static func home(_ profile: Int) -> Self {
        Self(about: .home, call: .home(profile: profile), fresh: .seconds(60))
    }
}

extension Query where Value == [Platform] {
    static func platforms(_ profile: Int, _ kind: Kind? = nil) -> Self {
        Self(about: .platforms, call: .platforms(profile: profile, kind: kind))
    }
}

/// The page of a title comes at once. What only its source knows follows.
private let soon = Duration.milliseconds(800)

extension Query where Value == Page {
    static func title(_ profile: Int, _ id: String) -> Self {
        Self(about: .title, call: .title(profile: profile, id: id)) { $0.complete ? nil : soon }
    }
}

extension Query where Value == Episodes {
    static func episodes(_ profile: Int, _ id: String) -> Self {
        Self(about: .episodes, call: .episodes(profile: profile, id: id)) { $0.complete ? nil : soon }
    }
}

extension Query where Value == [Channel] {
    static func channels(_ profile: Int, _ market: String, event: Bool = false) -> Self {
        let call = Call.channels(profile: profile, market: market, event: event)
        return Self(about: .channels, call: call, fresh: .seconds(60)) { _ in .seconds(120) }
    }
}

extension Query where Value == [String: [Programme]] {
    static func evening(_ profile: Int, _ market: String, from: Int) -> Self {
        Self(about: .evening, call: .evening(profile: profile, market: market, from: from))
    }
}

extension Query where Value == Schedule {
    static func schedule(_ profile: Int, _ id: String) -> Self {
        Self(about: .schedule, call: .schedule(profile: profile, id: id))
    }
}

extension Query where Value == [Showing] {
    static func programmes(_ profile: Int, _ text: String) -> Self {
        Self(about: .programmes, call: .searchProgrammes(profile: profile, q: text), fresh: .seconds(60))
    }
}

/// How many titles are asked for at a time.
let pageSize = 60

extension Query where Value == [Title] {
    static func similar(_ profile: Int, _ id: String) -> Self {
        Self(about: .similar, call: .similar(profile: profile, id: id))
    }

    static func search(_ profile: Int, _ text: String, _ kind: Kind, home: String) -> Self {
        Self(about: .search, call: .search(profile: profile, q: text, kind: kind, home: home, limit: 30))
    }

    static func offered(_ profile: Int, _ kind: Kind, platform: Int?, sort: Sort) -> Self {
        Self(about: .browse, call: .search(profile: profile, kind: kind, platform: platform, sort: sort, limit: 30))
    }

    /// Grows while someone goes down the page.
    static func browse(_ profile: Int, _ choice: Browsing, from offset: Int = 0) -> Self {
        let call = Call.search(
            profile: profile, kind: choice.kind, genre: choice.genre, platform: choice.platform, sort: choice.sort,
            limit: pageSize, offset: offset)
        return Self(about: .browse, call: call, fresh: .seconds(3600))
    }
}

/// What is shown of all films or series.
struct Browsing: Hashable {
    var kind: Kind
    var genre: String?
    var platform: Int?
    var sort = Sort.popular
}
