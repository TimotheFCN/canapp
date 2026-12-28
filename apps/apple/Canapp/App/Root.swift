import SwiftUI

/// Finds out who is there before showing anything else: the server, the account, the profile, and then the pages.
struct Root: View {
    let canapp: Canapp
    @Environment(\.scenePhase) private var phase

    var body: some View {
        SwiftUI.Group {
            if let connection = canapp.connection {
                Door().environment(connection.cache).id(ObjectIdentifier(connection.cache))
            } else {
                FindServer()
            }
        }
        .environment(canapp)
        .font(.plain)
        .foregroundStyle(Tint.text)
        .tint(Tint.act)
        .preferredColorScheme(.dark)
        .onChange(of: phase) { if phase == .active { canapp.connection?.cache.wake() } }
    }
}

private struct Door: View {
    @Environment(Cache.self) private var cache

    var body: some View {
        let door = cache[.door]
        SwiftUI.Group {
            if let account = door.value?.account {
                SignedIn(account: account).id(account.id)
            } else if door.failed {
                NoAnswer(about: .door)
            } else if let state = door.value?.state {
                SignInPage(new: state == .new)
            } else {
                Room(.lamp(Tint.door))
            }
        }
        .looks(at: .door)
    }
}

/// The server of this device does not answer: it may have moved.
private struct NoAnswer: View {
    let about: Subject
    @Environment(Canapp.self) private var canapp
    @Environment(Cache.self) private var cache
    @Environment(\.words) private var t

    var body: some View {
        Message(title: t(.wrong), hint: t(.wrongHint)) {
            Button {
                cache.changed(about)
            } label: {
                Act(t(.retry), main: true)
            }.main()
            Button(action: canapp.disconnect) { Act(t(.changeServer)) }.buttonStyle(.glass)
        }
        .room(.lamp(Tint.door))
    }
}

private struct SignedIn: View {
    let account: Account
    @Environment(Canapp.self) private var canapp
    @Environment(Cache.self) private var cache
    @State private var door = Guard()
    @State private var id = Settings.profile
    /// Someone wants to be asked who they are.
    @State private var asked = false

    var body: some View {
        let profiles = cache[.profiles]
        let all = profiles.value
        // Someone alone is not asked who they are.
        let chosen = all?.first { $0.id == id } ?? (asked || all?.count != 1 ? nil : all?.first)
        let profile = chosen.flatMap { $0.locked ? nil : $0 }
        let words = profile.map { Words($0.language) } ?? .ofDevice
        SwiftUI.Group {
            if profiles.failed {
                NoAnswer(about: .profiles)
            } else if let profile {
                Inside(account: account, profile: profile, door: door) { leave(profile) }.id(profile.id)
            } else if let all, all.isEmpty {
                FirstProfile(account: account, done: choose)
            } else if let all {
                WhoPage(account: account, profiles: all, choose: choose)
            } else {
                Room(.lamp(Tint.door))
            }
        }
        .looks(at: .profiles)
        .replies(to: account)
        .environment(\.words, words)
        .environment(\.locale, words.locale)
        .environment(door)
    }

    private func choose(_ profile: Profile) {
        Settings.profile = profile.id
        (id, asked) = (profile.id, false)
    }

    private func leave(_ profile: Profile) {
        Task {
            // Before anyone can choose again, or a PIN would not be asked. If that fails, the server still asks for it
            // later.
            if profile.pin { _ = try? await canapp.connection?.server.send(.closeProfile()) }
            cache.changed(.profiles)
            Settings.profile = nil
            (id, asked) = (nil, true)
        }
    }
}

/// Holds what lasts as long as this person watches.
private struct Inside: View {
    let account: Account
    let profile: Profile
    let door: Guard
    let leave: () -> Void
    @Environment(Canapp.self) private var canapp
    @State private var session: Session?

    var body: some View {
        ZStack {
            if let session { Shell(session: session) } else { Room(.lamp(Tint.of(profile.colour))) }
        }
        .onAppear {
            guard session == nil, let connection = canapp.connection else { return }
            session = Session(
                account: account, profile: profile, connection: connection, canapp: canapp, door: door, leave: leave)
        }
        .onChange(of: profile) { session?.profile = profile }
    }
}
