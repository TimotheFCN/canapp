#if os(iOS)
    import SwiftUI

    /// All of the same title together, the latest first.
    private func titles(_ all: [Saved]) -> [[Saved]] {
        Dictionary(grouping: all, by: \.title.id).values
            .sorted { ($0.map(\.added).max() ?? 0) > ($1.map(\.added).max() ?? 0) }
    }

    /// In the place of a page that cannot come: what can be watched without it.
    struct ReadyList: View {
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some View {
            List {
                Section {
                    Rows(titles: titles(session.downloads.ready(session.profile.id)))
                } header: {
                    Label(t(.offline), systemImage: "wifi.slash").font(.button).foregroundStyle(Tint.quiet)
                        .textCase(nil)
                }
            }
            .scrollContentBackground(.hidden)
        }
    }

    /// What is on this device, and the room it takes.
    struct DownloadsPage: View {
        @Environment(Session.self) private var session
        @Environment(\.words) private var t
        @State private var wifiOnly = Settings.wifiOnly
        /// Titles.
        @State private var chosen: Set<String> = []
        @State private var clearing = false

        var body: some View {
            let downloads = session.downloads
            let all = downloads.of(session.profile.id)
            let titles = titles(all)
            let coming = titles.filter { downloads.stage($0) != .ready }
            let here = titles.filter { downloads.stage($0) == .ready }
            let watched = downloads.ready(session.profile.id).filter { $0.watched?.finished == true }
            List(selection: $chosen) {
                Section { Storage() }
                    .listRowBackground(Color.clear)
                    .listRowInsets(.init(top: 0, leading: 4, bottom: 0, trailing: 4))
                    .selectionDisabled()
                if all.isEmpty {
                    Section { Message(t(.noDownloads), icon: "arrow.down.circle").padding(.vertical, 40) }
                        .listRowBackground(Color.clear)
                }
                if !coming.isEmpty {
                    Section {
                        Rows(titles: coming)
                    } header: {
                        SavedHeading(text: t(.downloading))
                    }
                }
                if !here.isEmpty {
                    Section {
                        Rows(titles: here)
                    } header: {
                        if !coming.isEmpty { SavedHeading(text: t(.onThisDevice)) }
                    }
                }
                Section {
                    if !watched.isEmpty {
                        Button(role: .destructive) {
                            clearing = true
                        } label: {
                            HStack {
                                Text(t(.deleteWatched))
                                Spacer()
                                Text(t.size(downloads.size(watched))).foregroundStyle(Tint.quiet)
                            }
                        }
                        .confirmationDialog(t(.deleteWatched), isPresented: $clearing) {
                            Button(t(.deleteWatched), role: .destructive) { downloads.remove(watched) }
                            Button(t(.cancel), role: .cancel) {}
                        }
                    }
                    Toggle(t(.wifiOnly), isOn: $wifiOnly).tint(Tint.lamp)
                }
                .font(.plain)
                .listRowBackground(Tint.fill)
                .selectionDisabled()
            }
            .scrollContentBackground(.hidden)
            .contentMargins(.top, 10, for: .scrollContent)
            .manages(all.filter { chosen.contains($0.title.id) }, $chosen, of: Set(titles.map(\.[0].title.id)))
            .room(.lamp(Tint.of(session.profile.colour)))
            .pageName(t(.downloads))
            .onChange(of: wifiOnly) {
                Settings.wifiOnly = wifiOnly
                downloads.changeNetworks()
            }
        }
    }

    private struct Rows: View {
        let titles: [[Saved]]

        var body: some View {
            ForEach(titles, id: \.[0].title.id) { ones in
                SwiftUI.Group {
                    if ones[0].episode == nil { SavedRow(one: ones[0]) } else { SeriesRow(ones: ones) }
                }
                .savedRow(ones)
            }
        }
    }

    /// Of one series, by season.
    struct DownloadedSeries: View {
        let title: Title
        @Environment(Navigator.self) private var navigator
        @Environment(Session.self) private var session
        @Environment(\.words) private var t
        @Environment(\.dismiss) private var dismiss
        /// Episodes.
        @State private var chosen: Set<String> = []

        var body: some View {
            let all = session.downloads.of(session.profile.id).filter { $0.title.id == title.id }
                .sorted { $0.place < $1.place }
            List(selection: $chosen) {
                ForEach(seasons(of: all.compactMap(\.episode)), id: \.self) { season in
                    let ones = all.filter { $0.place.season == season }
                    Section {
                        ForEach(ones) { SavedRow(one: $0).savedRow([$0]) }
                    } header: {
                        SavedHeading(text: t.season(season), more: session.downloads.size(ones, t))
                    }
                }
                if !session.isAway {
                    Section {
                        Button(t(.moreEpisodes), systemImage: "plus") { navigator.open(title) }
                            .font(.plain).listRowBackground(Tint.fill)
                    }
                    .selectionDisabled()
                }
            }
            .scrollContentBackground(.hidden)
            .contentMargins(.top, 10, for: .scrollContent)
            .manages(all.filter { chosen.contains($0.id) }, $chosen, of: Set(all.map(\.id)))
            .room(.lamp(Tint.of(session.profile.colour)))
            .pageName(title.name)
            .onChange(of: all.isEmpty) { if all.isEmpty { dismiss() } }
        }
    }

    // MARK: - Room

    /// How full this device is, and by what.
    private struct Storage: View {
        @Environment(Session.self) private var session
        @Environment(\.words) private var t
        @State private var free: Int?

        var body: some View {
            let used = session.downloads.used
            let others = used - session.downloads.size(session.downloads.ready(session.profile.id))
            VStack(alignment: .leading, spacing: 10) {
                HStack(alignment: .firstTextBaseline) {
                    Text(t(.spaceUsed(t.size(used)))).font(.heading)
                    Spacer()
                    if let free { Text(t(.spaceLeft(t.size(free)))).font(.small).foregroundStyle(Tint.quiet) }
                }
                GeometryReader { place in
                    let whole = Double(max(Disk.whole ?? 0, used + (free ?? 0), 1))
                    HStack(spacing: 2) {
                        // However little it is, one sees that there is something.
                        Tint.lamp.frame(width: used > 0 ? max(place.size.width * Double(used) / whole, 10) : 0)
                        Tint.fillMost.frame(
                            width: max(place.size.width * (whole - Double(used + (free ?? 0))) / whole, 0))
                        Tint.fill
                    }
                }
                .frame(height: 10)
                .clipShape(.capsule)
                if others > 0 {
                    Text("\(t(.otherProfiles))  ·  \(t.size(others))").font(.small).foregroundStyle(Tint.quiet)
                }
            }
            .monospacedDigit()
            .accessibilityElement(children: .combine)
            .task(id: used) { free = Disk.free }
        }
    }

    // MARK: - Rows

    private struct SavedHeading: View {
        let text: String
        var more: String?

        var body: some View {
            HStack(alignment: .firstTextBaseline) {
                Text(text).font(.heading).foregroundStyle(Tint.text)
                Spacer()
                if let more { Text(more).font(.small).foregroundStyle(Tint.quiet) }
            }
            .textCase(nil)
        }
    }

    private struct InList: ViewModifier {
        let ones: [Saved]
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        func body(content: Content) -> some View {
            content.listRowBackground(Tint.fill)
                .listRowInsets(.init(top: 10, leading: 12, bottom: 10, trailing: 12))
                .swipeActions {
                    Button(t(.remove), systemImage: "trash", role: .destructive) { session.downloads.remove(ones) }
                        .tint(.red)
                }
        }
    }

    extension View {
        fileprivate func savedRow(_ ones: [Saved]) -> some View { modifier(InList(ones: ones)) }
    }

    /// A picture, a name, and what there is to know.
    private struct SavedLine: View {
        let picture: String?
        let name: String
        let about: String
        let stage: Downloads.Stage
        var watched: Watch?
        var opens = false
        let press: () -> Void
        @Environment(\.editMode) private var mode

        var body: some View {
            Button(action: press) {
                HStack(spacing: 14) {
                    Picture(picture, .middle, name: name)
                        .overlay(alignment: .bottom) { if let watched { Bar(share: watched.share).padding(6) } }
                        .frame(width: 112, height: 63).rounded()
                    VStack(alignment: .leading, spacing: 4) {
                        Text(name).font(.name).lineLimit(2)
                        Text(about).font(.small).monospacedDigit()
                            .foregroundStyle(stage.isTrouble ? Tint.alert : Tint.quiet)
                        if case .coming(let share) = stage { Bar(share: share).padding(.top, 2) }
                    }
                    Spacer(minLength: 0)
                    if opens {
                        Image(systemName: "chevron.right").font(.small.weight(.semibold)).foregroundStyle(.tertiary)
                    }
                }
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            // The row itself is pressed when several are chosen.
            .allowsHitTesting(mode?.wrappedValue.isEditing != true)
        }
    }

    private struct SeriesRow: View {
        /// All of the same one.
        let ones: [Saved]
        @Environment(Navigator.self) private var navigator
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some View {
            let stage = session.downloads.stage(ones) ?? .ready
            let ready = ones.count { session.downloads.stage($0) == .ready }
            let count = ready == ones.count ? t(.countEpisodes(ones.count)) : t(.countOf(ready, ones.count))
            let about = [stage.isTrouble ? stage.text(t) : nil, count, session.downloads.size(ones, t)]
            SavedLine(
                picture: ones[0].title.wide ?? ones[0].still, name: ones[0].title.name,
                about: about.compactMap(\.self).joined(separator: "  ·  "), stage: stage, opens: true
            ) { navigator.open(.downloaded(ones[0].title)) }
        }
    }

    private struct SavedRow: View {
        let one: Saved
        @Environment(Navigator.self) private var navigator
        @Environment(Session.self) private var session
        @Environment(\.words) private var t
        @State private var removing = false

        var body: some View {
            let stage = session.downloads.stage(one)
            SavedLine(picture: one.still, name: name, about: about(stage), stage: stage, watched: one.watched) {
                if stage == .ready { navigator.watch(watching) } else { removing = true }
            }
            .removes([one], asked: $removing)
            .contextMenu {
                if !session.isAway {
                    Button(t(.more), systemImage: "info.circle") { navigator.open(one.title) }
                }
                Button(
                    stage == .ready ? t(.removeDownload) : t(.cancelDownload), systemImage: "trash", role: .destructive
                ) { session.downloads.remove([one]) }
            }
        }

        private var name: String {
            guard let episode = one.episode else { return one.title.name }
            return episode.name.map { "\(episode.number). \($0)" } ?? t(.episode(episode.number))
        }

        private func about(_ stage: Downloads.Stage) -> String {
            let size = session.downloads.size([one], t)
            let left = one.watched.flatMap { $0.finished ? nil : t.capital(t(.left(t.minutes($0.minutesLeft)))) }
            let length = one.minutes.flatMap { $0 > 0 ? t.minutes($0) : nil }
            return [stage == .ready ? left ?? length : stage.text(t), size].compactMap(\.self)
                .joined(separator: "  ·  ")
        }

        private var watching: Watching {
            let at = one.watched.flatMap { $0.finished ? nil : $0.position }
            return Watching(title: one.title, season: one.place.season, number: one.place.number, at: at)
        }
    }

    // MARK: - Several at once

    /// Chooses rows of a list, and deletes what they stand for.
    private struct Managing: ViewModifier {
        let ones: [Saved]
        @Binding var chosen: Set<String>
        let all: Set<String>
        @State private var mode = EditMode.inactive
        @State private var asked = false
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        func body(content: Content) -> some View {
            let editing = mode.isEditing
            content
                .environment(\.editMode, $mode)
                .toolbar {
                    if editing {
                        ToolbarItem(placement: .topBarLeading) {
                            Button(t(.all)) { chosen = chosen == all ? [] : all }
                        }
                        ToolbarItem(placement: .topBarTrailing) { Button(t(.done), action: stop) }
                    } else if !all.isEmpty {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button(t(.select)) { withAnimation { mode = .active } }.tint(.white)
                        }
                    }
                }
                .toolbarVisibility(editing ? .hidden : .automatic, for: .tabBar)
                .navigationBarBackButtonHidden(editing)
                .safeAreaBar(edge: .bottom) {
                    if editing {
                        Button(role: .destructive) {
                            asked = true
                        } label: {
                            let size = session.downloads.size(ones, t)
                            Text([t(.remove), size].compactMap(\.self).joined(separator: "  ·  "))
                                .font(.button).padding(.vertical, 5).frame(maxWidth: 400)
                        }
                        .buttonStyle(.glassProminent)
                        .tint(.red)
                        .disabled(ones.isEmpty)
                        .padding(.horizontal, Space.edge)
                        .padding(.bottom, 8)
                        .confirmationDialog(t(.downloads), isPresented: $asked) {
                            Button(t(.remove), role: .destructive) {
                                session.downloads.remove(ones)
                                stop()
                            }
                            Button(t(.cancel), role: .cancel) {}
                        }
                    }
                }
                .onChange(of: all.isEmpty) { if all.isEmpty { stop() } }
        }

        private func stop() {
            withAnimation { mode = .inactive }
            chosen = []
        }
    }

    extension View {
        /// `ones`: what is `chosen`.
        fileprivate func manages(_ ones: [Saved], _ chosen: Binding<Set<String>>, of all: Set<String>) -> some View {
            modifier(Managing(ones: ones, chosen: chosen, all: all))
        }
    }
#endif
