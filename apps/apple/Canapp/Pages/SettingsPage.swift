import SwiftUI

/// What this person prefers, and who this device belongs to. The rest is managed in the web app.
struct SettingsPage: View {
    @Environment(Session.self) private var session
    @Environment(Navigator.self) private var navigator
    @Environment(\.words) private var t
    @Environment(\.dismiss) private var dismiss
    @State private var leaving = false
    #if os(iOS)
        @State private var wifiOnly = Settings.wifiOnly
    #endif

    var body: some View {
        #if os(iOS)
            Form {
                Section { who.listRowBackground(Color.clear) }
                if shared { Section { change } }
                Section { choices }
                Section { downloads }
                Section { NavigationLink(t(.connectDevice)) { ConnectDevice() } }
                Section {
                    leave
                } footer: {
                    thanks
                }
            }
            .font(.plain)
            .scrollContentBackground(.hidden)
            .navigationTitle(t(.settings))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Close { dismiss() }
                }
            }
            .room(.lamp(Tint.of(session.profile.colour)))
        #else
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    who.padding(.bottom, 24)
                    choices
                    VStack(spacing: 16) {
                        if shared { change }
                        leave
                    }
                    .buttonStyle(LineStyle(chosen: true))
                    .padding(.vertical, 24)
                    thanks
                }
                .frame(width: 1000)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 40)
            }
            .scrollClipDisabled()
            .room(.lamp(Tint.of(session.profile.colour)))
        #endif
    }

    /// Several people, each with a profile.
    private var shared: Bool { session.account.kind == .shared }

    private var who: some View {
        HStack(spacing: ThisDevice.isTV ? 30 : 16) {
            let profile = session.profile
            Avatar(name: profile.name, colour: profile.colour, size: ThisDevice.isTV ? 100 : 56)
            VStack(alignment: .leading, spacing: 2) {
                Text(profile.name).font(.heading)
                let account = session.account.name
                if account != profile.name { Text(t(.accountOf(account))).font(.small).quiet() }
            }
        }
    }

    private var change: some View {
        Button {
            dismiss()
            session.leave()
        } label: {
            Setting(t(.switchProfile))
        }
    }

    private var choices: some View {
        ProfileChoices(
            language: Binding {
                session.profile.language
            } set: { new in
                session.change { $0.language = new }
            },
            market: Binding {
                session.profile.market
            } set: { new in
                session.change { $0.market = new }
            },
            original: Binding {
                session.profile.original
            } set: { new in
                session.change { $0.original = new }
            })
    }

    #if os(iOS)
        @ViewBuilder private var downloads: some View {
            Button {
                dismiss()
                navigator.open(.downloads)
            } label: {
                let size = session.downloads.size(session.downloads.ready(session.profile.id), t)
                HStack(spacing: 10) {
                    Setting(t(.downloads), size)
                    Image(systemName: "chevron.right").font(.small.weight(.semibold)).foregroundStyle(.tertiary)
                }
            }
            .foregroundStyle(Tint.text)
            Toggle(t(.wifiOnly), isOn: $wifiOnly).tint(Tint.lamp)
                .onChange(of: wifiOnly) {
                    Settings.wifiOnly = wifiOnly
                    session.downloads.changeNetworks()
                }
        }
    #endif

    private var leave: some View {
        Button(role: .destructive) {
            leaving = true
        } label: {
            Setting(t(.signOut), session.server.address.host())
        }
        .confirmationDialog(t(.signOut), isPresented: $leaving, titleVisibility: .visible) {
            if session.isAway {
                // It cannot be asked to forget this device, and may never answer again.
                Button(t(.changeServer), role: .destructive) { session.changeServer() }
            } else {
                Button(t(.signOut), role: .destructive) { session.signOut() }
            }
            Button(t(.cancel), role: .cancel) {}
        } message: {
            Text(session.downloads.isEmpty ? t(.signOutSure) : t(.signOutDownloads))
        }
    }

    private var thanks: some View {
        VStack(alignment: .leading, spacing: 12) {
            // Their terms ask for this logo and these words.
            Image(.TMDB).accessibilityLabel("TMDB")
            Text(
                """
                This product uses the TMDB API but is not endorsed or certified by TMDB. Streaming platforms by \
                JustWatch.
                """)
            Text("Canapp \(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")")
        }
        .font(.small)
        .foregroundStyle(Tint.quiet)
        .padding(.top, 20)
    }
}

#if os(iOS)
    /// Lets in another device that shows a code, such as a television.
    private struct ConnectDevice: View {
        @Environment(Session.self) private var session
        @Environment(Guard.self) private var door
        @Environment(\.words) private var t
        @State private var code = ""
        @State private var asker = Asker()
        @State private var connected = false
        @FocusState private var typing: Bool

        private static let length = 6

        var body: some View {
            Form {
                if connected {
                    Label(t(.deviceConnected), systemImage: "checkmark.circle.fill")
                        .font(.heading).foregroundStyle(Tint.lamp).listRowBackground(Color.clear)
                } else {
                    Section {
                        TextField("000000", text: $code)
                            .font(.big).monospacedDigit().keyboardType(.numberPad).textContentType(.oneTimeCode)
                            .focused($typing).accessibilityLabel(t(.code))
                    } footer: {
                        VStack(alignment: .leading, spacing: 12) {
                            Text(t(.connectDeviceHint))
                            Problem(text: asker.problem)
                        }
                        .font(.name)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .navigationTitle(t(.connectDevice))
            .room(.lamp(Tint.of(session.profile.colour)))
            .sensoryFeedback(.success, trigger: connected)
            .onAppear { typing = true }
            .onChange(of: code) {
                code = String(code.filter(\.isNumber).prefix(Self.length))
                if code.count == Self.length { connect() }
            }
        }

        private func connect() {
            let why = { ($0 as? Refused)?.status == 404 ? t(.codeUnknown) : refusal($0, wrong: t(.codeUnknown), t) }
            asker.ask(why, typed: $code) {
                let typed = TypedCode(code: code)
                connected = try await door.run { try await session.server.send(.approve(typed)) } != nil
            }
        }
    }
#endif

/// What can be changed, and what it is now.
private struct Setting: View {
    let name: String
    let value: String?

    init(_ name: String, _ value: String? = nil) {
        self.name = name
        self.value = value
    }

    var body: some View {
        HStack(spacing: 20) {
            Text(name)
            Spacer()
            if let value { Text(value).quiet() }
        }
        .lineLimit(1)
        #if os(tvOS)
            .padding(.horizontal, 28)
            .frame(height: 78)
        #endif
    }
}

/// One of the choices of a form. A television would open a page of its own for it, which not all that shows these has.
private struct Choose<Value: Hashable>: View {
    let name: String
    @Binding var chosen: Value
    let among: [Choice<Value>]

    var body: some View {
        let picker = Picker(name, selection: $chosen) { ForEach(among) { Text($0.text).tag($0.id) } }
        #if os(tvOS)
            Menu {
                picker.pickerStyle(.inline)
            } label: {
                Setting(name, among.first { $0.id == chosen }?.text)
            }
            .buttonStyle(LineStyle(chosen: true))
        #else
            // A picker only shows its name in a form.
            LabeledContent(name) { picker.labelsHidden() }
        #endif
    }
}

/// The language, country and sound of a person.
struct ProfileChoices: View {
    @Binding var language: String
    @Binding var market: String
    @Binding var original: Bool
    @Environment(Cache.self) private var cache
    @Environment(\.words) private var t

    var body: some View {
        SwiftUI.Group {
            Choose(
                name: t(.languageLabel), chosen: $language,
                among: Words.languages.map { Choice(id: $0, text: Words($0).spoken($0)) })
            Choose(name: t(.country), chosen: $market, among: countries.map { Choice(id: $0, text: t.market($0)) })
            Choose(
                name: t(.sound), chosen: $original,
                among: [Choice(id: false, text: t(.dubbed)), Choice(id: true, text: t(.original))])
        }
        .looks(at: .markets)
    }

    private var countries: [String] {
        let known = (cache[.markets].value ?? []).map(\.id).filter { $0 != "other" }
        return (known.contains(market) ? known : known + [market])
            .sorted { t.market($0).compare(t.market($1), locale: t.locale) == .orderedAscending }
    }
}
