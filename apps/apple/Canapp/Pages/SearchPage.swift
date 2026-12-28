import SwiftUI

/// Titles, channels, people and programmes, by a few letters.
struct SearchPage: View {
    @Environment(Navigator.self) private var navigator
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    /// What is looked for, once nobody types.
    @State private var q = ""

    var body: some View {
        @Bindable var navigator = navigator
        Sections {
            if q.count < 2 { Before() } else { Found(q: q) }
        }
        .room(.lamp(Tint.of(session.profile.colour)))
        .pageName(t(.search))
        #if os(tvOS)
            .searchable(text: $navigator.search, prompt: t(.searchHint))
        #else
            .searchable(
                text: $navigator.search, placement: .navigationBarDrawer(displayMode: .always),
                prompt: t(.searchHint)
            )
            .scrollDismissesKeyboard(.immediately)
        #endif
        .autocorrectionDisabled()
        .task(id: navigator.search) {
            let text = navigator.search.trimmingCharacters(in: .whitespaces)
            // Between two letters, nobody waits for an answer.
            if text != q { try? await Task.sleep(for: .milliseconds(300)) }
            if !Task.isCancelled { q = text }
        }
    }
}

/// While nothing is typed: what was looked for, and what everyone watches.
private struct Before: View {
    @Environment(Navigator.self) private var navigator
    @Environment(\.words) private var t

    var body: some View {
        let searches = Settings.searches
        if !searches.isEmpty {
            VStack(alignment: .leading, spacing: ThisDevice.isTV ? 22 : 12) {
                Heading(text: t(.recentSearches))
                Chips(choices: searches.map { Choice(id: $0, text: $0) }, chosen: nil) { navigator.search = $0 }
            }
        }
        Offered(name: t(.popularFilms), kind: .movie)
        Offered(name: t(.popularSeries), kind: .series)
    }
}

private struct Found: View {
    let q: String
    @Environment(Navigator.self) private var navigator
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @State private var open: Showing?

    var body: some View {
        let profile = session.profile
        let queries = [Kind.live, .movie, .series].map { Query.search(profile.id, q, $0, home: profile.market) }
        let (live, films, series) = (cache[queries[0]], cache[queries[1]], cache[queries[2]])
        let programmes = cache[.programmes(profile.id, q)]
        let titles = [live, films, series]
        let found = titles.contains { $0.value?.isEmpty == false } || programmes.value?.isEmpty == false
        VStack(alignment: .leading, spacing: Space.sections) {
            if !found {
                if titles.contains(where: \.failed) || programmes.failed {
                    Failed { cache.changed(.search, .programmes) }.padding(.top, 60)
                } else if titles.contains(where: { $0.value == nil }) || programmes.value == nil {
                    ShelfWaiting()
                } else {
                    Message(t(.nothing(q)), icon: "magnifyingglass").padding(.top, 60)
                }
            }
            if let live = live.value, !live.isEmpty {
                Shelf(heading: t(.channels), items: live, width: ThisDevice.isTV ? 320 : 160) { channel in
                    let market = channel.market.flatMap { $0 == profile.market ? nil : t.market($0) }
                    Card(name: channel.name, more: market) {
                        remember()
                        navigator.open(channel)
                    } picture: {
                        ChannelLogo(channel: channel)
                    }
                }
            }
            if let films = films.value, !films.isEmpty {
                Posters(heading: t(.films), titles: films, chosen: remember)
            }
            if let series = series.value, !series.isEmpty {
                Posters(heading: t(.series), titles: series, chosen: remember)
            }
            if let programmes = programmes.value, !programmes.isEmpty {
                Shelf(heading: t(.onTv), items: programmes, width: Space.still) { one in
                    let on = one.programme.when(Clock.present) == .on
                    let start = one.programme.start
                    let day = t.day(Date(timeIntervalSince1970: Double(start)))
                    Card(name: one.programme.title, more: on ? t(.now) : "\(day), \(t.time(start))") {
                        remember()
                        open = one
                    } picture: {
                        ChannelLogo(channel: one.channel).overlay(alignment: .bottom) {
                            if on { OnAir(programme: one.programme).padding(Space.round) }
                        }
                    }
                }
            }
        }
        .looks(at: queries[0])
        .looks(at: queries[1])
        .looks(at: queries[2])
        .looks(at: .programmes(profile.id, q))
        .sheet(item: $open) { ProgrammeSheet(channel: $0.channel, programme: $0.programme, replayDays: $0.replayDays) }
    }

    /// What led somewhere is worth finding again.
    private func remember() {
        Settings.searches = Array(([q] + Settings.searches.filter { $0 != q }).prefix(6))
    }
}
