import SwiftUI

/// A page of sections, one under the other.
struct Sections<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: Space.sections) { content }
                .padding(.vertical, ThisDevice.isTV ? 40 : 16)
        }
        .scrollClipDisabled(ThisDevice.isTV)
    }
}

struct HomePage: View {
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    /// What the picture at the top is about.
    @State private var shown: Featured?
    #if os(iOS)
        @State private var atTop = true
    #endif

    var body: some View {
        let profile = session.profile
        let home = cache[.home(profile.id)]
        let platforms = cache[.platforms(profile.id)].value ?? []
        SwiftUI.Group {
            if home.value == nil, session.isAway, !session.downloads.ready(profile.id).isEmpty {
                #if os(iOS)
                    ReadyList()
                #endif
            } else if home.failed {
                Failed { cache.changed(.home) }
            } else if let view = home.value {
                if view.live.isEmpty, view.rows.allSatisfy(\.titles.isEmpty) {
                    Message(t(.emptyHome), hint: hint, icon: "sofa")
                } else {
                    Rows(home: view, platforms: platforms, shown: $shown)
                }
            } else {
                VStack(spacing: Space.sections) {
                    ShelfWaiting()
                    ShelfWaiting()
                }
                .frame(maxHeight: .infinity)
            }
        }
        .room(Width.small.of((shown ?? home.value?.featured.first)?.details.backdrop), or: profile.colour)
        #if os(iOS)
            .onScrollGeometryChange(for: Bool.self) {
                $0.contentOffset.y + $0.contentInsets.top < 24
            } action: {
                atTop = $1
            }
            // The places already say that this is home: the name is only for the way back to it.
            .navigationTitle(t(.home))
            .toolbarTitleDisplayMode(.inline)
            .toolbar(removing: .title)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) { Brand() }.sharedBackgroundVisibility(.hidden)
                if !session.downloads.of(profile.id).isEmpty { ToDownloads(shown: atTop) }
                Me()
            }
        #endif
        .looks(at: .home(profile.id))
        .looks(at: .platforms(profile.id))
    }

    private var hint: String? {
        if session.profile.child { return nil }
        let mayAdd = session.account.kind == .admin || session.account.mayAddSources
        return mayAdd ? t(.emptyHomeHint) : t(.emptyHomeOthers)
    }
}

#if os(iOS)
    /// To what is on this device, with how much is still on its way. Out of sight it keeps its place, and it has no
    /// glass: the system would change the shape of the whole bar each time.
    private struct ToDownloads: ToolbarContent {
        let shown: Bool
        @Environment(Navigator.self) private var navigator
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some ToolbarContent {
            ToolbarItem(placement: .topBarTrailing) {
                let coming = session.downloads.coming(for: session.profile.id)
                Button {
                    navigator.open(.downloads)
                } label: {
                    Image(systemName: "arrow.down.circle").font(.system(size: 25))
                        .overlay(alignment: .topTrailing) { if coming > 0 { count(coming) } }
                        .frame(width: 44, height: 44)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t(.downloads))
                .accessibilityValue(coming > 0 ? "\(coming)" : "")
                .opacity(shown ? 1 : 0)
                .animation(.easeOut(duration: 0.2), value: shown)
                .allowsHitTesting(shown)
                .accessibilityHidden(!shown)
            }
            .sharedBackgroundVisibility(.hidden)
        }

        private func count(_ coming: Int) -> some View {
            Text("\(coming)").font(.custom("Onest", fixedSize: 11).weight(.bold)).monospacedDigit()
                .foregroundStyle(Tint.onLamp)
                .padding(.horizontal, 4)
                .frame(minWidth: 16, minHeight: 16)
                .background(Tint.lamp, in: .capsule)
                .offset(x: 6, y: -4)
        }
    }
#endif

private struct Rows: View {
    let home: Home
    let platforms: [Platform]
    @Binding var shown: Featured?
    @Environment(Navigator.self) private var navigator
    @Environment(Session.self) private var session
    @Environment(\.words) private var t

    var body: some View {
        let rows = home.rows.filter { !$0.titles.isEmpty }
        // The platforms come after what is popular.
        let before = (rows.lastIndex { $0.theme == .popular } ?? -1) + 1
        Sections {
            if !home.featured.isEmpty { Hero(featured: home.featured, shown: $shown) }
            if !home.resume.isEmpty {
                Shelf(heading: t(.keepWatching), items: home.resume, width: Space.still) { ResumeCard(resume: $0) }
            }
            if !home.live.isEmpty {
                Shelf(
                    heading: t(.onNow), items: home.live, width: Space.still, more: { navigator.place = .live }
                ) { OnNow(channel: $0) }
            }
            if !home.favourites.isEmpty { Posters(heading: t(.myList), titles: home.favourites) }
            suggestions(rows[..<before])
            if !platforms.isEmpty {
                Shelf(heading: t(.platforms), items: platforms, width: ThisDevice.isTV ? 180 : 84) { platform in
                    Card(ratio: 1, name: platform.name) {
                        navigator.open(.platform(platform))
                    } picture: {
                        Picture(platform.logo, .small, name: platform.name)
                    }
                }
            }
            suggestions(rows[before...])
        }
    }

    private func suggestions(_ rows: ArraySlice<Row>) -> some View {
        ForEach(Array(rows), id: \.self) { row in
            let kind = row.kind ?? .movie
            let rest: Browsing? =
                switch row.theme {
                case .forYou, .because: nil
                case .popular: Browsing(kind: kind)
                case .new: Browsing(kind: kind, sort: .recent)
                case .genre(let genre): Browsing(kind: kind, genre: genre)
                }
            Posters(
                heading: heading(row.theme, kind), titles: row.titles,
                more: rest.map { rest in { navigator.open(.browse(rest)) } })
        }
    }

    private func heading(_ theme: Theme, _ kind: Kind) -> String {
        let series = kind == .series
        return switch theme {
        case .forYou: t(.forYou)
        case .because(let name): t(.because(name))
        case .popular: series ? t(.popularSeries) : t(.popularFilms)
        case .new: series ? t(.newSeries) : t(.newFilms)
        case .genre(let genre): t.genreRow(genre, kind)
        }
    }
}

/// In one line, what a title is.
struct Facts: View {
    let of: [String?]

    var body: some View {
        Text(of.compactMap(\.self).joined(separator: "  ·  ")).font(.name).lineLimit(1)
    }
}

extension Featured {
    fileprivate func facts(_ t: Words) -> [String?] {
        [title.year.map(String.init), title.kind == .movie ? details.minutes.map(t.minutes) : nil]
            + details.genres.prefix(2).map(t.genre)
    }
}

#if os(tvOS)
    /// What is worth watching: the poster with the focus is the one that the page shows.
    private struct Hero: View {
        let featured: [Featured]
        @Binding var shown: Featured?
        @Environment(Navigator.self) private var navigator
        @Environment(\.words) private var t
        @FocusState private var near: String?

        var body: some View {
            let one = shown ?? featured[0]
            VStack(alignment: .leading, spacing: 18) {
                Spacer()
                Text(one.title.name).font(.big).lineLimit(2)
                Facts(of: one.facts(t))
                Text(one.details.plot ?? "").font(.plain).lineLimit(3, reservesSpace: true)
                    .foregroundStyle(Tint.quiet).frame(maxWidth: 1200, alignment: .leading)
                HStack(spacing: 32) {
                    ForEach(featured) { one in
                        Card(ratio: 2 / 3) {
                            navigator.open(one.title)
                        } picture: {
                            Picture(one.title.image, .small, name: one.title.name)
                        }
                        .accessibilityLabel(one.title.name)
                        .frame(width: 150)
                        .focused($near, equals: one.id)
                    }
                }
                .padding(.top, 20)
                .focusSection()
                .defaultFocus($near, one.id, priority: .userInitiated)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(width: 1760, height: 800, alignment: .leading)
            .containerRelativeFrame(.horizontal, alignment: .leading)
            .background(alignment: .topTrailing) {
                Backdrop(picture: one.details.backdrop).offset(x: 80, y: -220)
            }
            .onChange(of: near) { if let near { shown = featured.first { $0.id == near } } }
            .task {
                // They follow the focus at once.
                for one in featured {
                    if let url = Width.large.of(one.details.backdrop) {
                        _ = await Pictures.all.get(url, size: Width.large.size)
                    }
                }
            }
        }
    }
#else
    /// What is worth watching, one after the other.
    private struct Hero: View {
        let featured: [Featured]
        @Binding var shown: Featured?
        @Environment(Navigator.self) private var navigator
        @Environment(\.words) private var t
        @State private var id: String?

        var body: some View {
            ScrollView(.horizontal) {
                LazyHStack(spacing: Space.cards) {
                    ForEach(featured) { one in
                        Card(ratio: 16 / 10) {
                            navigator.open(one.title)
                        } picture: {
                            Picture(one.details.backdrop ?? one.title.wide, .large, name: one.title.name)
                                .overlay(alignment: .bottomLeading) { words(one) }
                        }
                        .accessibilityLabel(one.title.name)
                        .containerRelativeFrame(.horizontal) { width, _ in min(width - 2 * Space.edge, 480) }
                    }
                }
                .scrollTargetLayout()
            }
            .contentMargins(.horizontal, Space.edge, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            .scrollPosition(id: $id)
            .scrollIndicators(.hidden)
            .onChange(of: id) { shown = featured.first { $0.id == id } }
        }

        private func words(_ one: Featured) -> some View {
            VStack(alignment: .leading, spacing: 4) {
                Text(one.title.name).font(.heading).lineLimit(2).multilineTextAlignment(.leading)
                Text(one.facts(t).compactMap(\.self).joined(separator: "  ·  ")).font(.small).lineLimit(1)
            }
            .foregroundStyle(Tint.text)
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, 50)
            .background(LinearGradient(colors: [.clear, .black.opacity(0.75)], startPoint: .top, endPoint: .bottom))
        }
    }
#endif

/// A large picture that ends softly where the text and the rest of the page are. For a television.
struct Backdrop: View {
    let picture: String?

    var body: some View {
        ZStack {
            Picture(picture, .large, name: "")
                .id(picture)
                .transition(.opacity)
        }
        .animation(.easeOut(duration: 0.35), value: picture)
        .frame(width: 1440, height: 810)
        .mask {
            LinearGradient(
                stops: [
                    .init(color: .clear, location: 0), .init(color: .black.opacity(0.35), location: 0.25),
                    .init(color: .black, location: 0.62),
                ], startPoint: .leading, endPoint: .trailing)
        }
        .mask {
            LinearGradient(
                stops: [.init(color: .black, location: 0.45), .init(color: .clear, location: 1)],
                startPoint: .top, endPoint: .bottom)
        }
        .accessibilityHidden(true)
    }
}

extension Resume {
    var watching: Watching {
        Watching(title: title, season: watch.season, number: watch.number, at: watch.position)
    }
}

private struct ResumeCard: View {
    let resume: Resume
    @Environment(Navigator.self) private var navigator
    @Environment(Session.self) private var session
    @Environment(\.words) private var t

    var body: some View {
        let (title, watch) = (resume.title, resume.watch)
        // The next episode of a series has not begun: nothing is known of its length.
        let left = watch.position > 0 ? t(.left(t.minutes(watch.minutesLeft))) : nil
        let episode = watch.number > 0 ? t.episodeShort(watch.place) : nil
        Card(name: title.name, more: t.capital([episode, left].compactMap(\.self).joined(separator: ", "))) {
            navigator.watch(resume.watching)
        } picture: {
            Picture(title.wide ?? title.image, .middle, name: title.name)
                .overlay(alignment: .bottom) { if left != nil { Bar(share: watch.share).padding(Space.round) } }
        }
        .contextMenu {
            Button(t(.resume), systemImage: "play") { navigator.watch(resume.watching) }
            Button(t(.more), systemImage: "info.circle") { navigator.open(title) }
            Button(t(.remove), systemImage: "trash", role: .destructive) { session.forget(title.id) }
        }
    }
}
