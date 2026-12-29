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
    @Environment(Canapp.self) private var canapp
    @Environment(Cache.self) private var cache
    /// Who was here last. They do not wait for the server, which says soon if they are not any more.
    @State private var known = Settings.account

    var body: some View {
        let door = cache[.door]
        SwiftUI.Group {
            // Without anything to watch, one has to know that the server may have moved.
            let lost = door.failed && canapp.downloads.isEmpty
            if let account = door.value.map(\.account) ?? (lost ? nil : known) {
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
        .task {
            // An address that only exists at home does not say that it is out of reach.
            try? await Task.sleep(for: Session.patience)
            if !Task.isCancelled, door.value == nil { canapp.isSilent() }
        }
        .onChange(of: door.value, initial: true) {
            guard let door = door.value else { return }
            Settings.account = door.account
            if door.account == nil {
                // The next account has others.
                Settings.profiles = nil
                canapp.downloads.clear()
            }
        }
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
    /// The people of this account, as the server last said.
    @State private var known = Settings.profiles
    /// The server did not answer: someone with a PIN goes on as whom they were.
    @State private var alone = false
    /// Someone wants to be asked who they are.
    @State private var asked = false

    var body: some View {
        let profiles = cache[.profiles]
        let all = profiles.value ?? known
        // Someone alone is not asked who they are.
        let chosen = all?.first { $0.id == id } ?? (asked || all?.count != 1 ? nil : all?.first)
        let sure = profiles.value != nil || alone
        let profile = chosen.flatMap { $0.locked || ($0.pin && !sure) ? nil : $0 }
        let words = profile.map { Words($0.language) } ?? .ofDevice
        SwiftUI.Group {
            if profiles.failed, all == nil {
                NoAnswer(about: .profiles)
            } else if let profile {
                Inside(account: account, profile: profile, door: door) { leave(profile) }.id(profile.id)
            } else if !sure {
                Room(.lamp(Tint.door))
            } else if let all, all.isEmpty {
                FirstProfile(account: account, done: choose)
            } else if let all {
                WhoPage(account: account, profiles: all, choose: choose)
            } else {
                Room(.lamp(Tint.door))
            }
        }
        .looks(at: .profiles)
        .onChange(of: canapp.away, initial: true) { if canapp.away { alone = true } }
        .onChange(of: profiles.value, initial: true) { if let new = profiles.value { Settings.profiles = new } }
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
