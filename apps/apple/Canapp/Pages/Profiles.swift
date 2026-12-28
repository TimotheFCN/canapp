import SwiftUI

/// "Who is watching?", among the profiles of the account.
struct WhoPage: View {
    let account: Account
    let profiles: [Profile]
    let choose: (Profile) -> Void
    @Environment(\.words) private var t
    @State private var adding = false
    @State private var entering: Profile?
    @FocusState private var near: Int?

    var body: some View {
        let size: CGFloat = ThisDevice.isTV ? 220 : 104
        let space: CGFloat = ThisDevice.isTV ? 60 : 24
        ScrollView {
            VStack(spacing: ThisDevice.isTV ? 80 : 40) {
                Text(t(.who)).font(ThisDevice.isTV ? .big : .page).accessibilityAddTraits(.isHeader)
                LazyVGrid(
                    columns: [GridItem(.adaptive(minimum: size, maximum: size + 20), spacing: space)], spacing: 28
                ) {
                    ForEach(profiles) { one in
                        Person(name: one.name, locked: one.locked) {
                            if one.locked { entering = one } else { choose(one) }
                        } picture: {
                            Avatar(name: one.name, colour: one.colour, size: size)
                        }
                        .focused($near, equals: one.id)
                    }
                    Person(name: t(.newProfile)) {
                        adding = true
                    } picture: {
                        Image(systemName: "plus").font(.page).foregroundStyle(Tint.text)
                            .frame(width: size, height: size).background(Tint.fillMore, in: .circle)
                    }
                }
                // No wider than they are together, to stay in the middle.
                .frame(maxWidth: min(CGFloat(profiles.count + 1) * (size + 20 + space), ThisDevice.isTV ? 1500 : 560))
            }
            .padding(24)
            .containerRelativeFrame(.vertical) { height, _ in height }
        }
        .scrollBounceBehavior(.basedOnSize)
        // The room takes the colour of who comes near.
        .room(.lamp(Tint.of((profiles.first { $0.id == near } ?? profiles[0]).colour)))
        .sheet(item: $entering) { EnterPin(profile: $0, enter: choose) }
        .sheet(isPresented: $adding) {
            Panel(title: t(.newProfile)) {
                ProfileForm(account: account, like: profiles.first, button: t(.save), done: choose).padding(24)
            }
            .replies(to: account, above: true)
        }
    }
}

private struct Person<Pictured: View>: View {
    let name: String
    var locked = false
    let choose: () -> Void
    @ViewBuilder let picture: Pictured

    var body: some View {
        Button(action: choose) {
            VStack(spacing: ThisDevice.isTV ? 24 : 12) {
                picture
                    #if os(tvOS)
                        .hoverEffect(.highlight)
                    #endif
                HStack(spacing: 6) {
                    Text(name).font(.name).lineLimit(1)
                    if locked { Image(systemName: "lock.fill").imageScale(.small) }
                }
                .foregroundStyle(Tint.text)
            }
        }
        #if os(tvOS)
            .buttonStyle(.borderless)
            .buttonBorderShape(.circle)
        #else
            .buttonStyle(.plain)
        #endif
        .accessibilityLabel(name)
    }
}

/// The first profile of an account, made as it opens.
struct FirstProfile: View {
    let account: Account
    let done: (Profile) -> Void
    @Environment(\.words) private var t

    var body: some View {
        EntryLayout(
            title: t(.hello(account.name)), hint: account.kind == .shared ? t(.firstOfProfiles) : t(.firstProfile)
        ) {
            ProfileForm(account: account, like: nil, button: t(.continueSetup), done: done)
        }
    }
}

/// A new person, with all there is to choose. `like`: has the same language and country, most of the time.
private struct ProfileForm: View {
    let account: Account
    let like: Profile?
    let button: String
    let done: (Profile) -> Void
    @Environment(Canapp.self) private var canapp
    @Environment(Cache.self) private var cache
    @Environment(Guard.self) private var door
    @Environment(\.words) private var t
    @State private var name = ""
    @State private var colour = Int.random(in: 0..<Tint.people.count)
    @State private var language: String?
    @State private var market: String?
    @State private var original = false
    @State private var child = false
    @State private var asker = Asker()

    var body: some View {
        VStack(alignment: .leading, spacing: ThisDevice.isTV ? 30 : 18) {
            TextField(t(.name), text: $name)
                .textContentType(.givenName).submitLabel(.done).field()
                .onChange(of: name) { name = String(name.prefix(30)) }
            Flow(spacing: 14) {
                ForEach(Array(Tint.people.enumerated()), id: \.offset) { i, tint in
                    Button {
                        colour = i
                    } label: {
                        Circle().fill(tint).frame(width: ThisDevice.isTV ? 64 : 36).overlay {
                            if i == colour {
                                Image(systemName: "checkmark").fontWeight(.bold).foregroundStyle(Tint.ink)
                            }
                        }
                    }
                    #if os(tvOS)
                        .buttonStyle(.borderless).buttonBorderShape(.circle)
                    #else
                        .buttonStyle(.plain)
                    #endif
                    .accessibilityLabel("\(i + 1)")
                    .accessibilityAddTraits(i == colour ? .isSelected : [])
                }
            }
            VStack(spacing: ThisDevice.isTV ? 16 : 6) {
                ProfileChoices(
                    language: Binding {
                        chosenLanguage
                    } set: {
                        language = $0
                    },
                    market: Binding {
                        chosenMarket
                    } set: {
                        market = $0
                    }, original: $original)
                if account.kind != .admin { Toggle(t(.childProfile), isOn: $child) }
            }
            #if os(iOS)
                .labeledContentStyle(Between())
                .pickerStyle(.menu)
            #endif
            Problem(text: asker.problem)
            Button(action: save) { Act(button, main: true) }.main().disabled(asker.asking || name.isEmpty)
        }
        .onAppear { if account.kind != .shared, name.isEmpty { name = account.name } }
    }

    private var chosenLanguage: String { language ?? like?.language ?? t.language }

    /// By default the country of the device, if it is one we know.
    private var chosenMarket: String {
        if let known = market ?? like?.market { return known }
        let here = Locale.current.region?.identifier.lowercased() ?? ""
        let code = here == "gb" ? "uk" : here
        return cache[.markets].value?.contains { $0.id == code } == true ? code : "fr"
    }

    private func save() {
        guard let server = canapp.connection?.server, !name.isEmpty else { return }
        let new = NewProfile(
            child: child, colour: colour, language: chosenLanguage, market: chosenMarket,
            name: name.trimmingCharacters(in: .whitespaces), original: original)
        asker.ask({ refusal($0, wrong: t(.wrongPasswordOnly), t) }) {
            guard let made = try await door.run({ try await server.ask(.addProfile(new)) }) else { return }
            // Known before it is chosen.
            cache.put((cache[.profiles].value ?? []) + [made], for: .profiles)
            cache.changed(.profiles)
            done(made)
        }
    }
}

#if os(iOS)
    /// A name on the left, what is chosen on the right, outside of a form too.
    private struct Between: LabeledContentStyle {
        func makeBody(configuration: Configuration) -> some View {
            HStack {
                configuration.label
                Spacer()
                configuration.content
            }
            .frame(minHeight: 40)
        }
    }
#endif

/// Before entering someone's profile.
private struct EnterPin: View {
    let profile: Profile
    let enter: (Profile) -> Void
    @Environment(Canapp.self) private var canapp
    @Environment(Cache.self) private var cache
    @Environment(\.words) private var t
    @Environment(\.dismiss) private var dismiss
    @State private var pin = ""
    @State private var asker = Asker()

    var body: some View {
        Panel(title: t(.pinOf(profile.name))) {
            VStack(spacing: ThisDevice.isTV ? 40 : 26) {
                HStack(spacing: 16) {
                    ForEach(0..<4, id: \.self) { i in
                        Circle().fill(i < pin.count ? Tint.text : Tint.fillMost).frame(width: 16)
                    }
                }
                .accessibilityElement()
                .accessibilityValue("\(pin.count)")
                // Its place is kept: the digits must not move under a finger.
                Problem(text: asker.problem ?? " ")
                // Digits to go to: a remote does not have them.
                Grid(horizontalSpacing: ThisDevice.isTV ? 20 : 10, verticalSpacing: ThisDevice.isTV ? 20 : 10) {
                    ForEach(["123", "456", "789", " 0<"], id: \.self) { row in
                        GridRow {
                            ForEach(Array(row), id: \.self) { key in
                                if key == " " { Color.clear.frame(width: 1, height: 1) } else { button(key) }
                            }
                        }
                    }
                }
                .buttonStyle(.glass)
            }
            .padding(.vertical, 20)
            .frame(maxWidth: .infinity)
        }
    }

    private func button(_ key: Character) -> some View {
        Button {
            key == "<" ? pin = String(pin.dropLast()) : type(key)
        } label: {
            (key == "<" ? Act(nil, "delete.left", font: .heading) : Act(String(key), font: .heading))
                .frame(width: ThisDevice.isTV ? 90 : 66, height: ThisDevice.isTV ? 60 : 40)
        }
    }

    private func type(_ digit: Character) {
        guard !asker.asking, pin.count < 4, let server = canapp.connection?.server else { return }
        pin.append(digit)
        guard pin.count == 4 else { return }
        let typed = pin
        asker.ask({ refusal($0, wrong: t(.wrongPin), t) }) {
            defer { pin = "" }
            try await server.send(.openProfile(id: profile.id, Pin(pin: typed)))
            cache.put(try await server.ask(.profiles()), for: .profiles)
            // What was refused meanwhile is asked again.
            cache.changed()
            dismiss()
            enter(profile)
        }
    }
}

/// For a change that only who knows the password may make.
struct AskPassword: View {
    let account: Account
    let door: Guard
    @Environment(Canapp.self) private var canapp
    @Environment(\.words) private var t
    @State private var password = ""
    @State private var asker = Asker()
    @FocusState private var typing: Bool

    var body: some View {
        Panel(title: t(.confirmPassword)) {
            VStack(alignment: .leading, spacing: 18) {
                Text(t(.accountOf(account.name))).foregroundStyle(Tint.quiet)
                SecureField(t(.password), text: $password).textContentType(.password).submitLabel(.go)
                    .focused($typing).onSubmit(go).field()
                Problem(text: asker.problem)
                Button(action: go) { Act(t(.continueSetup), main: true) }.main()
                    .disabled(asker.asking || password.isEmpty)
            }
            .padding(24)
            .onAppear { typing = true }
        }
    }

    private func go() {
        asker.ask({ refusal($0, wrong: t(.wrongPasswordOnly), t) }, typed: $password) {
            try await canapp.connection?.server.send(.trust(Password(password: password)))
            door.asking?(true)
        }
    }
}
