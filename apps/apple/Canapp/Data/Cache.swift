import Foundation
import Observation

/// What questions are about, for `Cache.changed`.
enum Subject {
    case door, profiles, markets, home, genres, platforms, title, episodes, similar, channels, evening, schedule
    case search, programmes, browse
}

/// Something to look at, and how long an answer is good enough.
struct Query<Value: Decodable & Sendable> {
    let about: Subject
    let call: Call<Value>
    var fresh: Duration = .seconds(300)
    /// When to ask again while someone looks, for what changes by itself.
    var again: (Value) -> Duration? = { _ in nil }

    var key: String { call.address }
}

/// Who answers: the server, or a test.
protocol Asking {
    func ask<Value: Decodable & Sendable>(_ call: Call<Value>) async throws -> Value
}

extension Server: Asking {}

/// What the server said. It stays when the next answer fails.
@Observable
final class Answer<Value> {
    fileprivate(set) var value: Value?
    fileprivate(set) var error: (any Error)?

    /// Neither: on its way.
    var failed: Bool { value == nil && error != nil }
}

/// What the server said, shared by all pages, so that going back shows at once what was there.
@Observable
final class Cache {
    @ObservationIgnored private let server: any Asking
    @ObservationIgnored private var entries: [String: any Entry] = [:]
    @ObservationIgnored private var turn = 0
    private static let kept = 200

    init(server: any Asking) {
        self.server = server
    }

    subscript<Value>(query: Query<Value>) -> Answer<Value> { entry(query).answer }

    /// Keeps the answer up to date, as long as this runs.
    func look<Value>(at query: Query<Value>) async {
        let entry = entry(query)
        entry.watchers += 1
        entry.refresh()
        while !Task.isCancelled { try? await Task.sleep(for: .seconds(86_400)) }
        entry.watchers -= 1
    }

    /// Asks now, for what will be wanted soon.
    func expect<Value>(_ query: Query<Value>) {
        entry(query).refresh()
    }

    func put<Value>(_ value: Value, for query: Query<Value>) {
        entry(query).answer.value = value
    }

    /// What is about these is out of date, or everything: who looks at it gets it again.
    func changed(_ about: Subject...) {
        for entry in entries.values where about.isEmpty || about.contains(entry.about) { entry.expire() }
    }

    /// The app is looked at again.
    func wake() {
        for entry in entries.values where entry.watchers > 0 { entry.refresh() }
    }

    private func entry<Value>(_ query: Query<Value>) -> Kept<Value> {
        turn += 1
        if let known = entries[query.key] as? Kept<Value> {
            known.used = turn
            return known
        }
        if entries.count >= Self.kept {
            let idle = entries.filter { $0.value.watchers == 0 }
            if let oldest = idle.min(by: { $0.value.used < $1.value.used }) { entries[oldest.key] = nil }
        }
        let new = Kept(query: query, server: server)
        new.used = turn
        entries[query.key] = new
        return new
    }
}

private protocol Entry: AnyObject {
    var about: Subject { get }
    var watchers: Int { get }
    var used: Int { get }
    func expire()
    func refresh()
}

private final class Kept<Value: Decodable & Sendable>: Entry {
    let answer = Answer<Value>()
    var watchers = 0
    var used = 0
    private let query: Query<Value>
    private let server: any Asking
    private var until: ContinuousClock.Instant?
    private var asking: Task<Void, Never>?

    init(query: Query<Value>, server: any Asking) {
        self.query = query
        self.server = server
    }

    var about: Subject { query.about }

    func expire() {
        until = nil
        // What was asked before a change does not know about it.
        asking?.cancel()
        asking = nil
        if watchers > 0 { ask() }
    }

    func refresh() {
        if until.map({ $0 <= .now }) ?? true { ask() }
    }

    private func ask(after pause: Duration = .zero, tries: Int = 0) {
        guard asking == nil else { return }
        asking = Task {
            try? await Task.sleep(for: pause)
            if Task.isCancelled { return }
            let next = await answer(tries: tries)
            if Task.isCancelled { return }
            asking = nil
            guard let next else { return }
            // Nobody looks any more: the next one who does will ask.
            guard watchers > 0 else { return until = nil }
            ask(after: next.pause, tries: next.tries)
        }
    }

    /// Whether to ask again.
    private func answer(tries: Int) async -> (pause: Duration, tries: Int)? {
        do {
            let value = try await server.ask(query.call)
            guard !Task.isCancelled else { return nil }
            answer.value = value
            answer.error = nil
            until = .now + query.fresh
            return query.again(value).map { ($0, 0) }
        } catch {
            guard !Task.isCancelled else { return nil }
            if tries == 0, !(error is Refused) { return (.milliseconds(500), 1) }
            answer.error = error
            return nil
        }
    }
}
