import SwiftUI

/// The server this device belongs to, if one was found.
@Observable
final class Canapp {
    struct Connection {
        let server: Server
        let cache: Cache
    }

    private(set) var connection: Connection?
    /// Something did not work, and nothing on the screen says so.
    var failed = false

    init() {
        if let address = Settings.address { open(address) }
    }

    func connect(_ typed: String) async -> Bool {
        guard let address = await Server.find(typed) else { return false }
        Settings.address = address
        open(address)
        return true
    }

    func disconnect() {
        connection?.server.forget()
        connection = nil
        Settings.address = nil
        Settings.profile = nil
    }

    private func open(_ address: URL) {
        let server = Server(address: address) { [weak self] status in
            // Signed out on another device, or a profile that asks for its PIN again.
            if status == 401 { self?.connection?.cache.changed(.door) }
            if status == 423 { self?.connection?.cache.changed(.profiles) }
        }
        connection = Connection(server: server, cache: Cache(server: server))
    }
}

/// Makes changes that need the password when it was not given lately.
@Observable
final class Guard {
    /// Someone waits for the password: whether it was given.
    private(set) var asking: ((Bool) -> Void)?
    /// Changes are made in a sheet. Nothing can open under it.
    fileprivate(set) var covered = false

    /// Nothing if the person prefers not to give it.
    func run<Value>(_ change: () async throws -> Value) async throws -> Value? {
        do {
            return try await change()
        } catch let refused as Refused where refused.status == 403 {
            let given = await withCheckedContinuation { waiting in
                asking = { [self] in
                    // Only once: closing what asks is also an answer.
                    asking = nil
                    waiting.resume(returning: $0)
                }
            }
            return given ? try await change() : nil
        }
    }
}

/// What a change has to ask or to say.
private struct Replies: ViewModifier {
    let account: Account
    /// In a sheet, and not in the pages under it.
    let above: Bool
    @Environment(Canapp.self) private var canapp
    @Environment(Guard.self) private var door
    @Environment(\.words) private var t

    func body(content: Content) -> some View {
        let here = door.covered == above
        content
            .sheet(
                isPresented: Binding {
                    here && door.asking != nil
                } set: {
                    if !$0 { door.asking?(false) }
                }
            ) {
                AskPassword(account: account, door: door)
            }
            .alert(
                t(.wrong),
                isPresented: Binding {
                    here && canapp.failed
                } set: {
                    canapp.failed = $0
                }
            ) {
            } message: {
                Text(t(.wrongHint))
            }
            .onAppear { if above { door.covered = true } }
            .onDisappear { if above { door.covered = false } }
    }
}

extension View {
    func replies(to account: Account, above: Bool = false) -> some View {
        modifier(Replies(account: account, above: above))
    }
}

/// Who is in: the account of this device and the profile chosen on it.
@Observable
final class Session {
    let account: Account
    /// The server may know it better meanwhile.
    var profile: Profile
    let server: Server
    let cache: Cache
    private let canapp: Canapp
    private let door: Guard
    /// Back to "Who is watching?". Only shared accounts ask.
    let leave: () -> Void

    init(
        account: Account, profile: Profile, connection: Canapp.Connection, canapp: Canapp, door: Guard,
        leave: @escaping () -> Void
    ) {
        self.account = account
        self.profile = profile
        server = connection.server
        cache = connection.cache
        self.canapp = canapp
        self.door = door
        self.leave = leave
    }

    func favourite(_ id: String, _ keep: Bool) {
        attempt { [self] in
            try await server.send(keep ? .keep(profile: profile.id, id: id) : .unkeep(profile: profile.id, id: id))
            personalChanged()
        }
    }

    /// Removes a title from what can be continued.
    func forget(_ id: String) {
        attempt { [self] in
            try await server.send(.forget(profile: profile.id, id: id))
            personalChanged()
        }
    }

    func change(_ change: (inout NewProfile) -> Void) {
        var new = NewProfile(
            child: profile.child, colour: profile.colour, language: profile.language, market: profile.market,
            name: profile.name, original: profile.original)
        change(&new)
        attempt { [self] in
            let done = try await door.run { try await server.ask(.changeProfile(id: profile.id, new)) }
            // In another country, everything may be different.
            if done != nil { cache.changed() }
        }
    }

    /// This device is not signed in any more.
    func signOut() {
        attempt { [self] in
            do {
                let here = try await server.ask(.devices()).first(where: \.here)
                if let here, try await door.run({ try await server.send(.dismiss(id: here.id)) }) == nil { return }
            } catch let no as Refused where no.status == 401 {
                // Someone else signed it out meanwhile.
            }
            Settings.profile = nil
            cache.changed(.door)
        }
    }

    /// What a profile watched or kept changed.
    func personalChanged() { cache.changed(.home, .title, .channels) }

    /// While a card is still being pressed, its page can already be on its way.
    func expect(_ title: Title) {
        cache.expect(.title(profile.id, title.id))
        if title.kind == .series { cache.expect(.episodes(profile.id, title.id)) }
    }

    private func attempt(_ change: @escaping () async throws -> Void) {
        Task {
            do { try await change() } catch { canapp.failed = true }
        }
    }
}
