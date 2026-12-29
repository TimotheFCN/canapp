import Foundation

/// The server's list of the parts of a stream.
nonisolated struct PartList: Equatable, Sendable {
    struct Part: Equatable, Sendable {
        let number: Int
        let length: Double
    }

    var parts: [Part] = []
    var ended = false

    /// Nothing if this is not such a list.
    init?(_ text: String) {
        guard text.hasPrefix("#EXTM3U") else { return nil }
        var length = 0.0
        for line in text.split(separator: "\n") {
            if line.hasPrefix("#EXTINF:") {
                length = Double(line.dropFirst(8).prefix { $0 != "," }) ?? 0
            } else if line == "#EXT-X-ENDLIST" {
                ended = true
            } else if let number = line.wholeMatch(of: /part-(\d+)\.m4s/)?.1 {
                parts.append(Part(number: Int(number)!, length: length))
            }
        }
    }
}

/// From where to where a stream was received, in seconds since its beginning: the start of the first list that was read.
/// A channel loses its oldest parts while it is watched.
nonisolated struct Received: Equatable, Sendable {
    private(set) var start = 0.0
    private(set) var end = 0.0
    private(set) var longest = 0.0
    private(set) var count = 0
    private(set) var ended = false
    private var last = -1

    init() {}

    /// All of it is there.
    init(whole length: Double) { (end, count, ended) = (length, 1, true) }

    var range: ClosedRange<Double> { start...max(start, end) }

    mutating func read(_ list: PartList) {
        // A list that ends sooner than the one before says nothing new, and would move the start.
        guard let newest = list.parts.last, newest.number >= last else { return }
        for part in list.parts where part.number > last {
            end += part.length
            longest = max(longest, part.length)
            last = part.number
        }
        start = end - list.parts.reduce(0) { $0 + $1.length }
        count = list.parts.count
        ended = list.ended
    }
}
