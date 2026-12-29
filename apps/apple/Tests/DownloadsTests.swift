import Foundation
import Testing

@testable import Canapp

/// Answers as a server would, with what the test says.
private nonisolated final class Pretend: URLProtocol, @unchecked Sendable {
    nonisolated(unsafe) static var answer: (_ method: String, _ path: String, _ body: Data) -> String? = { _, _, _ in
        nil
    }

    override class func canInit(with request: URLRequest) -> Bool { request.url?.host() == "pretend.test" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}

    override func startLoading() {
        var body = Data()
        if let stream = request.httpBodyStream {
            stream.open()
            var some = [UInt8](repeating: 0, count: 4096)
            while case let count = stream.read(&some, maxLength: some.count), count > 0 { body += some[..<count] }
        }
        let (method, path, sent) = (request.httpMethod!, request.url!.path(), body)
        let text = DispatchQueue.main.sync { Self.answer(method, path, sent) }
        guard let text else { return client!.urlProtocol(self, didFailWithError: URLError(.cannotConnectToHost)) }
        let answer = HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!
        client!.urlProtocol(self, didReceive: answer, cacheStoragePolicy: .notAllowed)
        client!.urlProtocol(self, didLoad: Data(text.utf8))
        client!.urlProtocolDidFinishLoading(self)
    }
}

@Suite(.serialized, .timeLimit(.minutes(1)))
final class DownloadsTests {
    /// Brings what the test puts down.
    private final class Hands: Carrier {
        let tell: Courier.Tell
        private(set) var parcels: [String] = []

        init(tell: @escaping Courier.Tell) { self.tell = tell }

        func carried() async -> Set<String> { [] }
        func carry(_ parcel: String, _ request: URLRequest, anywhere: Bool) { parcels.append(parcel) }
        func putDown() async {}
        func drop(_ id: String) async {}

        func bring(_ id: String) throws {
            let playing = """
                {"address": "/x", "id": "\(id)", "version": 7, "at": 0, "from": 0, "duration": 5400, "quality": "fhd",
                "qualities": ["fhd"], "versions": [7], "audio": [], "subtitles": []}
                """
            try Data(playing.utf8).write(to: Disk.file(id, Saved.playing))
            try Data("film".utf8).write(to: Disk.file(id, Saved.film))
            tell(.arrived(id: id))
        }
    }

    private let film = Title(event: false, id: "movie:1", kind: .movie, name: "Metropolis", versions: 1)
    private let downloads = Downloads()
    private var hands: Hands!
    private var asked: [(what: String, body: String)] = []
    /// What the server lets this device keep, or nothing when it is out of reach.
    private var listed: [String]? = []
    /// Of each file, once the server knows it.
    private var size: Int?

    init() async throws {
        Pretend.answer = { [unowned self] method, path, body in
            asked.append(("\(method) \(path)", String(decoding: body, as: UTF8.self)))
            guard let listed else { return nil }
            let all = listed.map { id in
                """
                {"id": "\(id)", "title": "movie:1", "season": 0, "number": 0, "version": 7, "quality": "fhd",
                "state": "waiting", "share": 0, "size": \(size.map(String.init) ?? "null")}
                """
            }
            return "[\(all.joined(separator: ","))]"
        }
        downloads.server = Server(address: URL(string: "http://pretend.test")!, through: [Pretend.self])
        downloads.clear()
        downloads.begin { [unowned self] tell in
            hands = Hands(tell: tell)
            return hands
        }
        downloads.clear()
        // What is on its way is known a moment later.
        try await Task.sleep(for: .milliseconds(20))
    }

    isolated deinit { downloads.clear() }

    private func keep(_ id: String) async throws {
        listed = [id]
        #expect(try await downloads.keep(film, version: 7, weight: 8000, minutes: 60, for: 1))
    }

    @Test func `a film arrives, can be watched, and the server hears it`() async throws {
        try await keep("a")
        let one = try #require(downloads.one(1, film.id))
        #expect(downloads.stage(one) == .waiting)
        #expect(Set(hands.parcels) == ["a/film.mp4", "a/playing.json"])
        #expect(downloads.playing(1, Watching(title: film)) == nil)
        try hands.bring("a")
        #expect(downloads.stage(one) == .ready)
        #expect(downloads.playing(1, Watching(title: film))?.file == Disk.file("a", Saved.film))
        // They chose another version, or are someone else.
        #expect(downloads.playing(1, Watching(title: film, version: 8)) == nil)
        #expect(downloads.playing(2, Watching(title: film)) == nil)
        try await downloads.agree(for: 1)
        #expect(asked.last?.body.contains(#""received":["a"]"#) == true)
    }

    @Test func `nothing is kept that no source has`() async throws {
        #expect(try await !downloads.keep(film, version: 7, for: 1))
        #expect(downloads.isEmpty)
    }

    @Test func `its size is a guess, then what the server says, then that of the file`() async throws {
        try await keep("a")
        let one = try #require(downloads.one(1, film.id))
        #expect(downloads.size(one) == 3_600_000_000)
        #expect(downloads.used == 0)
        size = 3_100_000_000
        try await downloads.agree(for: 1)
        #expect(downloads.size(one) == 3_100_000_000)
        #expect(downloads.expected == 3_100_000_000)
        try hands.bring("a")
        #expect(downloads.size(one) == 4)
        #expect(downloads.used == 4)
        #expect(downloads.expected == 0)
    }

    @Test func `a film that does not fit waits for room`() async throws {
        size = .max
        try await keep("a")
        let one = try #require(downloads.one(1, film.id))
        #expect(downloads.stage(one) == .cramped)
        #expect(hands.parcels.isEmpty)
        size = 1000
        try await downloads.agree(for: 1)
        #expect(downloads.stage(one) == .waiting)
        #expect(hands.parcels.count == 2)
    }

    @Test func `what the server does not list any more is deleted`() async throws {
        try await keep("a")
        try hands.bring("a")
        listed = nil
        try? await downloads.agree(for: 1)
        #expect(!downloads.isEmpty)
        listed = []
        try await downloads.agree(for: 1)
        #expect(downloads.isEmpty)
        #expect(!Disk.has("a", Saved.film))
    }

    @Test func `what was deleted without the server is said later`() async throws {
        try await keep("a")
        listed = nil
        downloads.remove(downloads.of(1))
        try await Task.sleep(for: .milliseconds(50))
        listed = ["a"]
        asked = []
        try await downloads.agree(for: 1)
        #expect(downloads.isEmpty)
        #expect(asked.last?.what == "DELETE /api/downloads/a")
    }

    @Test func `how far someone got without the server is said later, with its time`() async throws {
        try await keep("a")
        let watch = Watch(duration: 5400, number: 0, position: 600, season: 0)
        downloads.saw(watch, 1, film.id)
        #expect(downloads.one(1, film.id)?.watched == watch)
        let seen = try #require(downloads.one(1, film.id)?.seen)
        asked = []
        try await downloads.agree(for: 1)
        #expect(asked.first?.what == "PUT /api/progress")
        #expect(asked.first?.body.contains("\"seen\":\(seen)") == true)
        #expect(downloads.one(1, film.id)?.seen == nil)
    }

    @Test func `another run of the app finds them`() async throws {
        try await keep("a")
        try hands.bring("a")
        let later = Downloads()
        later.server = downloads.server
        later.begin(with: Hands.init)
        #expect(later.playing(1, Watching(title: film)) != nil)
    }
}
