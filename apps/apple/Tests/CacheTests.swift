import Foundation
import Testing

@testable import Canapp

@Suite(.timeLimit(.minutes(1)))
struct CacheTests {
    /// Answers with the number of the question, when the test says so.
    private final class Fake: Asking {
        private(set) var asked = 0
        var fails: (any Error)?
        var holds = false

        func ask<Value: Decodable & Sendable>(_ call: Call<Value>) async throws -> Value {
            asked += 1
            let answer = asked
            while holds { try await Task.sleep(for: .milliseconds(2)) }
            if let fails { throw fails }
            return answer as! Value
        }
    }

    private let server = Fake()
    private let cache: Cache
    private let query = Query<Int>(about: .home, call: Call("GET", "/home"))

    init() { cache = Cache(server: server) }

    private func until(_ holds: () -> Bool) async throws {
        while !holds() { try await Task.sleep(for: .milliseconds(2)) }
    }

    /// Long enough for a question that should not be asked.
    private func pause() async throws { try await Task.sleep(for: .milliseconds(50)) }

    @Test func `going back shows what was there without asking again`() async throws {
        cache.expect(query)
        try await until { cache[query].value == 1 }
        cache.expect(query)
        try await pause()
        #expect(server.asked == 1)
        #expect(cache[query].value == 1)
    }

    @Test func `an old answer is shown while a new one comes`() async throws {
        let old = Query<Int>(about: .home, call: query.call, fresh: .zero)
        cache.expect(old)
        try await until { cache[old].value == 1 }
        server.holds = true
        cache.expect(old)
        try await until { server.asked == 2 }
        #expect(cache[old].value == 1)
        server.holds = false
        try await until { cache[old].value == 2 }
    }

    @Test func `who looks at what changed gets it again`() async throws {
        let look = Task { await cache.look(at: query) }
        defer { look.cancel() }
        try await until { cache[query].value == 1 }
        cache.changed(.profiles)
        try await pause()
        #expect(server.asked == 1)
        cache.changed(.home)
        try await until { cache[query].value == 2 }
    }

    @Test func `an answer asked for before a change does not count`() async throws {
        let look = Task { await cache.look(at: query) }
        defer { look.cancel() }
        server.holds = true
        try await until { server.asked == 1 }
        cache.changed(.home)
        try await until { server.asked == 2 }
        server.holds = false
        try await until { cache[query].value != nil }
        try await pause()
        #expect(cache[query].value == 2)
    }

    @Test func `what is not complete is asked again until it is`() async throws {
        let growing = Query<Int>(
            about: .browse, call: Call("GET", "/films"), again: { $0 < 3 ? .milliseconds(5) : nil })
        let look = Task { await cache.look(at: growing) }
        defer { look.cancel() }
        try await until { cache[growing].value == 3 }
        try await pause()
        #expect(server.asked == 3)
    }

    @Test func `a lost connection is tried once more, a refusal is not`() async throws {
        server.fails = URLError(.networkConnectionLost)
        let look = Task { await cache.look(at: query) }
        defer { look.cancel() }
        try await until { cache[query].failed }
        #expect(server.asked == 2)

        let other = Query<Int>(about: .home, call: Call("GET", "/other"))
        server.fails = Refused(status: 404, body: Data(), retryAfter: nil)
        let lookElsewhere = Task { await cache.look(at: other) }
        defer { lookElsewhere.cancel() }
        try await until { cache[other].failed }
        #expect(server.asked == 3)
    }

    @Test func `what was shown stays when the server stops answering`() async throws {
        let look = Task { await cache.look(at: query) }
        defer { look.cancel() }
        try await until { cache[query].value == 1 }
        server.fails = Refused(status: 500, body: Data(), retryAfter: nil)
        cache.changed()
        try await until { cache[query].error != nil }
        #expect(cache[query].value == 1)
        #expect(!cache[query].failed)
    }
}
