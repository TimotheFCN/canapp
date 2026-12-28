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
