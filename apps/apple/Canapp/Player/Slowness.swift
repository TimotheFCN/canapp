import Foundation

nonisolated extension Quality {
    /// Best first. Below, a slow network is not the only thing one sees.
    private static let steps: [Quality] = [.uhd, .fhd, .hd]

    static func lowest(_ all: Quality?...) -> Quality? { steps.last { all.contains($0) } }

    /// The best of these that is less than this one.
    func below(in qualities: [Quality]) -> Quality? {
        guard let index = Self.steps.firstIndex(of: self) else { return nil }
        return Self.steps[(index + 1)...].first(where: qualities.contains)
    }
}

/// Watches one stream, and says once that the network is too slow for it.
nonisolated struct Slowness {
    /// Parts in a row that took longer to come than to watch.
    private static let lateParts = 3
    /// Ready, with which a slow part does not matter.
    private static let enough = 10.0
    /// A source that breaks stops the picture once, and the server notices.
    private static let stops = 3
    private static let within = 120.0
    private static let afterJump = 5.0

    private var late = 0
    private var stopped: [Double] = []
    private var jumped: Double
    private var told = false

    /// Times are in seconds, by any clock that only goes forward.
    init(now: Double) {
        jumped = now
    }

    /// Whether that was one too many.
    mutating func received(length: Double, took: Double, ahead: Double) -> Bool {
        late = took > length && ahead < Self.enough ? late + 1 : 0
        return late >= Self.lateParts && say()
    }

    /// The picture also stops after a jump.
    mutating func jumped(now: Double) {
        jumped = now
        late = 0
    }

    /// The picture stands still, because nothing is ready.
    mutating func stopped(now: Double) -> Bool {
        guard now - jumped >= Self.afterJump else { return false }
        stopped = stopped.filter { now - $0 < Self.within } + [now]
        return stopped.count >= Self.stops && say()
    }

    /// The server has more, and it does not come.
    mutating func waits(for seconds: Double, longest: Double) -> Bool {
        seconds > max(6, longest * 2) && say()
    }

    private mutating func say() -> Bool {
        defer { told = true }
        return !told
    }
}
