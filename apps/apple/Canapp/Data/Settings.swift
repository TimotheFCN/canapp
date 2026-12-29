import Foundation

/// What this device remembers by itself. The rest is on the server.
enum Settings {
    private static let kept = UserDefaults.standard

    /// Of the server.
    static var address: URL? {
        get { kept.url(forKey: "address") }
        set { kept.set(newValue, forKey: "address") }
    }

    static var profile: Int? {
        get { kept.object(forKey: "profile") as? Int }
        set { kept.set(newValue, forKey: "profile") }
    }

    /// Who was there last, for when the server is out of reach.
    static var account: Account? {
        get { read("account") }
        set { write(newValue, "account") }
    }

    static var profiles: [Profile]? {
        get { read("profiles") }
        set { write(newValue, "profiles") }
    }

    /// Of the downloads.
    static var wifiOnly: Bool {
        get { kept.object(forKey: "wifiOnly") as? Bool ?? true }
        set { kept.set(newValue, forKey: "wifiOnly") }
    }

    private static func read<Value: Decodable>(_ name: String) -> Value? {
        kept.data(forKey: name).flatMap { try? JSONDecoder().decode(Value.self, from: $0) }
    }

    private static func write(_ value: (some Encodable)?, _ name: String) {
        kept.set(value.flatMap { try? JSONEncoder().encode($0) }, forKey: name)
    }

    /// The latest searches, newest first.
    static var searches: [String] {
        get { kept.stringArray(forKey: "searches") ?? [] }
        set { kept.set(newValue, forKey: "searches") }
    }

    /// What the server knows the player of this device by. It gives one stream to each, so changing channel works even
    /// when the subscription allows only one, and so does coming back after the app was closed.
    static let player: String = {
        if let known = kept.string(forKey: "player") { return known }
        let new = UUID().uuidString
        kept.set(new, forKey: "player")
        return new
    }()
}
