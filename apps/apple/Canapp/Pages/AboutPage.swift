import SwiftUI

/// A film or series. `known`: what the card that was pressed knew.
struct AboutPage: View {
    let known: Title
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t

    var body: some View {
        let profile = session.profile
        let asked = cache[.title(profile.id, known.id)]
        let page = asked.value
        let title = page?.title ?? known
        let similar = cache[.similar(profile.id, known.id)].value ?? []
        SwiftUI.Group {
            if asked.failed {
                if (asked.error as? Refused)?.status == 404 {
                    Message(t(.notFound))
                } else {
                    Failed { cache.changed(.title) }
                }
            } else {
                Sections {
                    Top(title: title, page: page)
                    if title.kind == .series { EpisodeShelf(title: title, watched: page?.watched) }
                    if let details = page?.details { People(details: details) }
                    if let platforms = page?.platforms, !platforms.isEmpty { Platforms(platforms: platforms) }
                    if !similar.isEmpty { Posters(heading: t(.similar), titles: similar) }
                }
                #if os(iOS)
                    .ignoresSafeArea(edges: .top)
                #endif
            }
        }
        .room(Width.small.of(title.image), or: profile.colour)
        #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
        #endif
        .looks(at: .title(profile.id, known.id))
        .looks(at: .similar(profile.id, known.id))
        .looks(at: title.kind == .series ? .episodes(profile.id, known.id) : nil)
    }
}

private struct Top: View {
    let title: Title
    let page: Page?
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        #if os(tvOS)
            HStack(alignment: .top, spacing: 60) {
                Picture(title.image, .middle, name: title.name).frame(width: 340, height: 510).rounded()
                Told(title: title, page: page)
            }
            .padding(.top, 20)
            .frame(maxWidth: .infinity, minHeight: 640, alignment: .topLeading)
            .background(alignment: .topTrailing) {
                Backdrop(picture: page?.details.backdrop).offset(x: 80, y: -200)
            }
        #else
            let wide = size == .regular
            VStack(alignment: .leading, spacing: 0) {
                // Under the bar. A pull makes it larger.
                Picture(page?.details.backdrop ?? title.wide ?? title.image, .large, name: "")
                    .containerRelativeFrame(.vertical) { height, _ in height * (wide ? 0.5 : 0.42) }
                    .mask(
                        LinearGradient(
                            stops: [.init(color: .black, location: 0.55), .init(color: .clear, location: 1)],
                            startPoint: .top, endPoint: .bottom)
                    )
                    .visualEffect { picture, place in
                        let pulled = max(place.frame(in: .scrollView).minY, 0)
                        return picture.scaleEffect(1 + pulled / max(place.size.height, 1), anchor: .bottom)
                    }
                    .padding(.top, -16)
                Told(title: title, page: page)
                    .padding(.horizontal, Space.edge)
                    .padding(.top, wide ? -90 : -44)
                    .frame(maxWidth: 760, alignment: .leading)
            }
        #endif
    }
}

private struct Told: View {
    let title: Title
    let page: Page?
    @Environment(Navigator.self) private var navigator
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @Environment(\.horizontalSizeClass) private var size
    @State private var choosing = false
    @State private var whole = false

    var body: some View {
        let film = title.kind == .movie
        let details = page?.details
        let started = film ? page?.watched.first { $0.position > 30 && !$0.finished } : nil
        let tv = ThisDevice.isTV
        VStack(alignment: .leading, spacing: tv ? 24 : 12) {
            Text(title.name).font(tv ? .big : .page).lineLimit(3).minimumScaleFactor(0.7)
                .accessibilityAddTraits(.isHeader)
            Flow(spacing: tv ? 20 : 10) {
                Facts(
                    of: [
                        title.year.map(String.init), film ? details?.minutes.map(t.minutes) : nil,
                        details?.age.map(t.age),
                    ] + (details?.genres ?? []).prefix(3).map(t.genre))
                if tv { badges }
            }
            #if os(tvOS)
                buttons(film: film, started: started)
                // Room for it before it is there, so that nothing moves.
                Text(details?.plot ?? "").font(.plain).foregroundStyle(Tint.quiet)
                    .lineLimit(5, reservesSpace: true).frame(maxWidth: 1000, alignment: .leading)
            #else
                buttons(film: film, started: started)
                // They come later. Over the buttons, they would move them.
                Flow(spacing: 8) { badges }
                if let plot = details?.plot {
                    Text(plot).font(.plain).foregroundStyle(Tint.quiet).lineLimit(whole ? nil : 4)
                        .contentShape(.rect)
                        .onTapGesture { withAnimation { whole.toggle() } }
                }
            #endif
        }
        .sheet(isPresented: $choosing) {
            VersionSheet(title: title, versions: page?.versions ?? [], at: started?.position)
        }
    }

    private var badges: some View {
        ForEach(marks(of: page?.versions ?? [], home: session.profile.market, t), id: \.self) { mark in
            Text(mark).font(.small).lineLimit(1)
                .padding(.horizontal, ThisDevice.isTV ? 12 : 6).padding(.vertical, 1)
                .overlay { RoundedRectangle(cornerRadius: 5).strokeBorder(Tint.fillMost) }
        }
    }

    private func buttons(film: Bool, started: Watch?) -> some View {
        let space: CGFloat = ThisDevice.isTV ? 24 : 12
        return VStack(alignment: .leading, spacing: space) {
            if size == .compact {
                main(film: film, started: started)
                if let started { left(of: started) }
                Flow(spacing: 8) { others(film: film, started: started) }
            } else {
                Flow(spacing: space) {
                    main(film: film, started: started)
                    others(film: film, started: started)
                }
                if let started { left(of: started) }
            }
        }
        .padding(.vertical, ThisDevice.isTV ? 8 : 4)
        #if os(tvOS)
            .focusSection()
        #endif
    }

    @ViewBuilder
    private func main(film: Bool, started: Watch?) -> some View {
        if film {
            PlayButton(text: started == nil ? t(.watch) : t(.resume)) {
                navigator.watch(Watching(title: title, at: started?.position))
            }
        } else {
            NextUp(title: title, watched: page?.watched)
        }
    }

    @ViewBuilder
    private func others(film: Bool, started: Watch?) -> some View {
        let kept = page?.favourite == true
        SwiftUI.Group {
            if started != nil {
                Button {
                    navigator.watch(Watching(title: title, at: 0))
                } label: {
                    Act(t(.fromStart), "arrow.counterclockwise")
                }
            }
            Button {
                session.favourite(title.id, !kept)
            } label: {
                Act(kept ? t(.inList) : t(.addToList), kept ? "checkmark" : "plus")
            }
            .disabled(page == nil)
            if film, let page, page.versions.count > 1 {
                Button {
                    choosing = true
                } label: {
                    Act(t(.languageAndQuality), "captions.bubble")
                }
            }
        }
        .buttonStyle(.glass)
    }

    private func left(of started: Watch) -> some View {
        HStack(spacing: 14) {
            Bar(share: started.share).frame(width: ThisDevice.isTV ? 420 : 180)
            Text(t.capital(t(.left(t.minutes(started.minutesLeft))))).font(.small).foregroundStyle(Tint.quiet)
        }
    }
}

/// As wide as a phone, where it is what one came for.
private struct PlayButton: View {
    let text: String
    let play: () -> Void
    @Environment(\.horizontalSizeClass) private var size

    var body: some View {
        Button(action: play) {
            Act(text, "play.fill", main: true).frame(maxWidth: !ThisDevice.isTV && size == .compact ? .infinity : nil)
        }
        .main()
    }
}

/// The episode to go on with.
private struct NextUp: View {
    let title: Title
    let watched: [Watch]?
    @Environment(Navigator.self) private var navigator
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t

    var body: some View {
        let episodes = cache[.episodes(session.profile.id, title.id)].value
        let next = watched.flatMap { upNext(episodes?.episodes ?? [], watched: $0) }
        if next != nil || episodes?.complete != true {
            let which = watched?.isEmpty == false ? next.map { t.episodeShort($0.episode.place) } : nil
            let verb = next.map { $0.at > 0 } == true ? t(.resume) : t(.watch)
            PlayButton(text: [verb, which].compactMap(\.self).joined(separator: " ")) {
                guard let (episode, at) = next else { return }
                navigator.watch(Watching(title: title, season: episode.season, number: episode.number, at: at))
            }
        }
    }
}

private struct EpisodeShelf: View {
    let title: Title
    let watched: [Watch]?
    @Environment(Navigator.self) private var navigator
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @State private var chosen: Int?

    var body: some View {
        let asked = cache[.episodes(session.profile.id, title.id)]
        let all = asked.value?.episodes ?? []
        if asked.failed || (asked.value?.complete == true && all.isEmpty) {
            Failed(title: t(.noEpisodes)) { cache.changed(.episodes) }
        } else if !all.isEmpty {
            let watched = watched ?? []
            let numbers = seasons(of: all)
            let next = upNext(all, watched: watched)?.episode
            let season = chosen ?? next?.season ?? numbers[0]
            VStack(alignment: .leading, spacing: ThisDevice.isTV ? 28 : 14) {
                if numbers.count > 1 {
                    Chips(choices: numbers.map { Choice(id: $0, text: t.season($0)) }, chosen: season) { chosen = $0 }
                }
                Shelf(
                    heading: numbers.count > 1 ? nil : t(.episodes), items: all.filter { $0.season == season },
                    width: Space.still, start: next?.season == season ? next?.id : nil
                ) { episode in
                    let seen = watched.first { $0.place == episode.place }
                    Card(
                        name: episode.name.map { "\(episode.number). \($0)" } ?? t(.episode(episode.number)),
                        more: episode.minutes.flatMap { $0 > 0 ? t.minutes($0) : nil }
                    ) {
                        let at = seen.flatMap { $0.finished ? nil : $0.position }
                        navigator.watch(
                            Watching(title: title, season: episode.season, number: episode.number, at: at))
                    } picture: {
                        Picture(episode.image, .middle).overlay(alignment: .bottom) {
                            if let seen { Bar(share: seen.share).padding(Space.round) }
                        }
                    }
                }
                .id(season)
            }
        }
    }
}

/// Leads to what else these people made.
struct People: View {
    let details: Details
    @Environment(Navigator.self) private var navigator
    @Environment(\.words) private var t

    var body: some View {
        if details.director != nil || !details.cast.isEmpty {
            Titled(heading: t(.cast)) {
                if let director = details.director {
                    Button {
                        navigator.look(for: director)
                    } label: {
                        HStack(spacing: 8) {
                            Text(t(.directedBy)).font(.small).quiet()
                            Text(director)
                        }
                    }
                    .buttonStyle(ChipStyle(chosen: false))
                }
                ForEach(details.cast.prefix(6), id: \.self) { name in
                    Button(name) { navigator.look(for: name) }.buttonStyle(ChipStyle(chosen: false))
                }
            }
        }
    }
}

private struct Platforms: View {
    let platforms: [Platform]
    @Environment(Navigator.self) private var navigator
    @Environment(\.words) private var t

    var body: some View {
        Titled(heading: platforms.count > 1 ? t(.platforms) : t(.platform)) {
            ForEach(platforms) { platform in
                Button {
                    navigator.open(.platform(platform))
                } label: {
                    HStack(spacing: 10) {
                        if platform.logo != nil { PlatformLogo(platform: platform, size: ThisDevice.isTV ? 44 : 24) }
                        Text(platform.name)
                    }
                }
                .buttonStyle(ChipStyle(chosen: false))
            }
        }
    }
}

private struct Titled<Content: View>: View {
    let heading: String
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: ThisDevice.isTV ? 22 : 12) {
            Heading(text: heading)
            Flow(spacing: ThisDevice.isTV ? 16 : 8) { content }.padding(.horizontal, Space.edge)
        }
        #if os(tvOS)
            .focusSection()
        #endif
    }
}

/// One after the other, on as many lines as it takes.
struct Flow: Layout {
    var spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let places = places(in: proposal.width ?? .infinity, subviews)
        return CGSize(width: places.map(\.maxX).max() ?? 0, height: places.map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, place) in zip(subviews, places(in: bounds.width, subviews)) {
            view.place(
                at: CGPoint(x: bounds.minX + place.minX, y: bounds.minY + place.midY), anchor: .leading,
                proposal: ProposedViewSize(place.size))
        }
    }

    private func places(in width: CGFloat, _ subviews: Subviews) -> [CGRect] {
        var places: [CGRect] = []
        var line: [Int] = []
        var (x, y, height): (CGFloat, CGFloat, CGFloat) = (0, 0, 0)
        // What is on the same line has the same middle.
        func close() {
            for i in line { places[i].origin.y = y + (height - places[i].height) / 2 }
        }
        for view in subviews {
            var size = view.sizeThatFits(.unspecified)
            if size.width > width { size = view.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
            if x > 0, x + size.width > width {
                close()
                y += height + spacing
                (line, x, height) = ([], 0, 0)
            }
            line.append(places.count)
            places.append(CGRect(origin: CGPoint(x: x, y: y), size: size))
            x += size.width + spacing
            height = max(height, size.height)
        }
        close()
        return places
    }
}
