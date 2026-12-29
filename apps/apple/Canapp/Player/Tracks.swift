import Foundation

/// Something to choose, and what to say about it.
struct Choice<ID: Hashable>: Identifiable {
    let id: ID
    let text: String
    var more: String?
}

/// The language, and what sets a track apart from the others: "Français", "Canada, audiodescription". What the file
/// calls it is only shown if its language is unknown.
func named(_ tracks: [Track], _ t: Words) -> [Choice<Int?>] {
    // The person's language first, the others in the order of the file.
    let languages = [t.language] + tracks.map(\.language)
    let sorted = tracks.sorted {
        let (a, b) = (languages.firstIndex(of: $0.language)!, languages.firstIndex(of: $1.language)!)
        return (a, $0.purpose.rank, $0.index) < (b, $1.purpose.rank, $1.index)
    }
    var known: [String: Int] = [:]
    return sorted.enumerated().map { i, track in
        guard let language = track.language else {
            return Choice(id: track.index, text: track.name ?? t(.track(i + 1)))
        }
        let markets = Set(tracks.filter { $0.language == language }.compactMap(\.market))
        let market = markets.count > 1 ? track.market.map(t.market) : nil
        let more = [market, t.purpose(track.purpose)].compactMap(\.self).joined(separator: ", ")
        let text = t.spoken(language)
        known["\(text) \(more)", default: 0] += 1
        let nth = known["\(text) \(more)"]!
        return Choice(
            id: track.index, text: nth > 1 ? "\(text) \(nth)" : text, more: more.isEmpty ? nil : t.capital(more))
    }
}

extension Purpose {
    fileprivate var rank: Int { Self.allCases.firstIndex(of: self)! }
}

/// What a person wants to read, in this title and the next ones.
enum Wish: Equatable {
    /// What the server suggests.
    case suggested
    case off
    case like(Track)
}

extension Playing {
    /// On this device, and not a stream of the server.
    var file: URL? { URL(string: address).flatMap { $0.isFileURL ? $0 : nil } }

    /// The track most like the one a person chose, perhaps in another version.
    func subtitles(for wish: Wish) -> Int? {
        switch wish {
        case .suggested: return subtitlesSuggested
        case .off: return nil
        case .like(let track):
            let same = subtitles.filter { $0.language == track.language && $0.purpose == track.purpose }
            return (same.first { $0.market == track.market } ?? same.first)?.index
        }
    }

    /// Whether there is anything to choose among the tracks.
    var hasTracks: Bool { audio.count > 1 || hasSubtitles }

    /// Here or in another quality.
    var hasSubtitles: Bool { !subtitles.isEmpty || subtitlesIn != nil }
}
