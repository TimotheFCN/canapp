import Foundation

/// Something to ask the server for. `API.swift` has all of them.
nonisolated struct Call<Answer: Decodable & Sendable>: Sendable {
    let method: String
    let path: String
    let query: [(name: String, value: String)]
    let body: Data?

    init(
        _ method: String, _ path: String, query: [(String, (any CustomStringConvertible)?)] = [],
        body: (any Encodable)? = nil
    ) {
        self.method = method
        self.path = path
        self.query = query.compactMap { name, value in value.map { (name, "\($0)") } }
        self.body = body.map { try! JSONEncoder().encode($0) }
    }

    /// What is about the same thing has the same address.
    var address: String {
        query.isEmpty ? path : path + "?" + query.map { "\($0.name)=\(segment($0.value))" }.joined(separator: "&")
    }
}

/// The answer to what only has to be done.
nonisolated struct Nothing: Decodable, Sendable {}

/// An answer that is not a success.
nonisolated struct Refused: Error {
    let status: Int
    let body: Data
    /// In seconds.
    let retryAfter: Int?
}

/// A part of an address. Also for what follows a "?", where a "+" would be read as a space.
nonisolated func segment(_ value: some CustomStringConvertible) -> String {
    "\(value)".addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-._~")))!
}

/// One Canapp server. A cookie, which the system keeps, signs this device in.
nonisolated final class Server: Sendable {
    let address: URL
    /// Told the status of each answer, whoever asked, and nothing when none came.
    private let heard: @MainActor @Sendable (Int?) -> Void
    private let http: URLSession

    init(
        address: URL, through protocols: [AnyClass] = [],
        heard: @escaping @MainActor @Sendable (Int?) -> Void = { _ in }
    ) {
        self.address = address
        self.heard = heard
        let settings = URLSessionConfiguration.default
        // The server itself waits for a source up to half a minute.
        settings.timeoutIntervalForRequest = 40
        // What is worth keeping is in `Cache`.
        settings.urlCache = nil
        settings.protocolClasses = protocols + (settings.protocolClasses ?? [])
        settings.httpAdditionalHeaders = ["user-agent": ThisDevice.name]
        http = URLSession(configuration: settings)
    }

    func ask<Answer>(_ call: Call<Answer>) async throws -> Answer {
        let (data, _) = try await exchange(call)
        return try await Self.read(data)
    }

    /// Only the status tells some answers apart.
    @discardableResult
    func send(_ call: Call<Nothing>) async throws -> Int {
        try await exchange(call).1
    }

    @concurrent
    private static func read<Answer: Decodable & Sendable>(_ data: Data) async throws -> Answer {
        try JSONDecoder().decode(Answer.self, from: data)
    }

    private func exchange<Answer>(_ call: Call<Answer>) async throws -> (Data, Int) {
        var request = URLRequest(url: url(call.address))
        request.httpMethod = call.method
        request.httpBody = call.body
        if call.body != nil { request.setValue("application/json", forHTTPHeaderField: "content-type") }
        let (data, response): (Data, URLResponse)
        do {
            (data, response) = try await http.data(for: request)
        } catch {
            if (error as? URLError)?.code != .cancelled, !Task.isCancelled { await heard(nil) }
            throw error
        }
        let answer = response as! HTTPURLResponse
        await heard(answer.statusCode)
        answer.value(forHTTPHeaderField: "date").flatMap(Clock.date).map(Clock.serverSays)
        guard 200..<300 ~= answer.statusCode else {
            let later = answer.value(forHTTPHeaderField: "retry-after").flatMap { Int($0) }
            throw Refused(status: answer.statusCode, body: data, retryAfter: later)
        }
        return (data, answer.statusCode)
    }

    /// Of a file next to the server's pages, or already complete.
    func url(_ path: String) -> URL {
        URL(string: path, relativeTo: address)!.absoluteURL
    }

    /// The picture of a channel, which only the server can reach.
    func logo(_ channel: Title, for profile: Int) -> URL? {
        channel.image == nil ? nil : url("/api/picture?profile=\(profile)&id=\(segment(channel.id))")
    }

    /// What the system keeps for this server.
    var cookies: [HTTPCookie] { HTTPCookieStorage.shared.cookies(for: address) ?? [] }

    func forget() {
        cookies.forEach(HTTPCookieStorage.shared.deleteCookie)
    }
}

nonisolated extension Server {
    private static let port = 8100

    /// What someone may mean by what they typed, the most likely first.
    static func candidates(_ typed: String) -> [URL] {
        var text = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        while text.hasSuffix("/") { text.removeLast() }
        let all: [String]
        if text.contains("://") {
            all = [text]
        } else {
            let named = text.contains(/:\d+$/)
            let open = named ? ["http://\(text)"] : ["http://\(text):\(port)", "http://\(text)"]
            // A bare number or name is a machine at home, which rarely has a certificate.
            let host = text.prefix { $0 != ":" }
            let home = !host.contains(".") || host.allSatisfy { $0.isNumber || $0 == "." } || host.hasSuffix(".local")
            all = home ? open + ["https://\(text)"] : ["https://\(text)"] + open
        }
        return all.compactMap { URL(string: $0) }.filter { $0.host()?.isEmpty == false }
    }

    /// The first of the candidates where a Canapp server answers.
    static func find(_ typed: String) async -> URL? {
        for address in candidates(typed) {
            if (try? await Server(address: address).ask(.door())) != nil { return address }
            if Task.isCancelled { return nil }
        }
        return nil
    }
}
