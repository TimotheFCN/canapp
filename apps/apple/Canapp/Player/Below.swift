#if os(iOS)
    import SwiftUI

    /// Under the buttons of a phone held upright: what else there is to watch.
    struct Below: View {
        let theatre: Theatre
        let playback: Playback
        /// Where what is watched begins. Not all that is around it, which is new four times a second.
        let start: Int?
        /// It stays from one channel to the next.
        @State private var zapping = false
        @Environment(\.words) private var t

        var body: some View {
            let title = playback.wanted.title
            switch title.kind {
            case .live:
                if title.guide == nil {
                    channels
                } else {
                    PlayedProgrammes(
                        playback: playback, at: start.map(Double.init) ?? playback.time,
                        other: theatre.beside.count > 1 ? t(.channels) : nil, showsOther: $zapping
                    ) { channels }
                    .id(title.id)
                }
            case .series: EpisodeList(theatre: theatre, wanted: playback.wanted).id(title.id)
            case .movie: Film(title: title)
            }
        }

        private var channels: some View {
            let current = playback.wanted.title.id
            return Lines(items: theatre.beside, start: current) { channel in
                Button {
                    if channel.id != current { theatre.watch(Watching(title: channel.title)) }
                } label: {
                    ChannelLine(channel: channel)
                }
                .buttonStyle(LineStyle(chosen: channel.id == current))
            }
        }
    }

    /// A long list that opens where one is.
    private struct Lines<Item: Identifiable, Content: View>: View {
        let items: [Item]
        let start: Item.ID?
        @ViewBuilder let line: (Item) -> Content

        var body: some View {
            ScrollViewReader { scroll in
                ScrollView {
                    LazyVStack(spacing: 2) { ForEach(items) { line($0).id($0.id) } }
                        .padding(.horizontal, Space.edge - 10)
                        .padding(.vertical, 8)
                }
                .onAppear {
                    // With one before it, to see that there are.
                    if let i = items.firstIndex(where: { $0.id == start }) {
                        scroll.scrollTo(items[max(i - 1, 0)].id, anchor: .top)
                    }
                }
            }
        }
    }

    private struct EpisodeList: View {
        let theatre: Theatre
        let wanted: Watching
        @State private var chosen: Int?
        @Environment(\.words) private var t

        var body: some View {
            let (cache, profile) = (theatre.session.cache, theatre.session.profile.id)
            let all = theatre.episodes(of: wanted.title)
            let watched =
                cache[.title(profile, wanted.title.id)].value?.watched
                ?? theatre.session.downloads.of(profile).filter { $0.title.id == wanted.title.id }.compactMap(\.watched)
            let numbers = seasons(of: all)
            let season = chosen ?? wanted.season
            let here = EpisodeCard.Place(season: wanted.season, number: wanted.number)
            VStack(spacing: 6) {
                if numbers.count > 1 {
                    Chips(choices: numbers.map { Choice(id: $0, text: t.season($0)) }, chosen: season) { chosen = $0 }
                } else if !all.isEmpty {
                    Heading(text: t(.episodes))
                }
                if !all.isEmpty {
                    Lines(items: all.filter { $0.season == season }, start: here) { episode in
                        let seen = watched.first { $0.place == episode.place }
                        Button {
                            let at = seen.flatMap { $0.finished ? nil : $0.position }
                            if episode.place != here {
                                theatre.watch(
                                    Watching(
                                        title: wanted.title, season: episode.season, number: episode.number, at: at))
                            }
                        } label: {
                            line(episode, seen, here: episode.place == here)
                        }
                        .buttonStyle(LineStyle(chosen: episode.place == here))
                    }
                    .id(season)
                }
            }
            .onChange(of: wanted.season) { chosen = nil }
        }

        private func line(_ episode: EpisodeCard, _ seen: Watch?, here: Bool) -> some View {
            HStack(alignment: .top, spacing: 14) {
                Picture(episode.image, .small).frame(width: 120, height: 67.5)
                    .overlay(alignment: .bottom) { if let seen { Bar(share: seen.share).padding(6) } }
                    .rounded()
                VStack(alignment: .leading, spacing: 3) {
                    Text(episode.name.map { "\(episode.number). \($0)" } ?? t(.episode(episode.number)))
                        .font(.name).lineLimit(2)
                    if let minutes = episode.minutes, minutes > 0 { Text(t.minutes(minutes)).font(.small).quiet() }
                    if here, let plot = episode.plot { Text(plot).font(.small).quiet().lineLimit(3) }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .padding(10)
        }
    }

    private struct Film: View {
        let title: Title
        @Environment(Cache.self) private var cache
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some View {
            let details = cache[.title(session.profile.id, title.id)].value?.details
            let similar = cache[.similar(session.profile.id, title.id)].value ?? []
            ScrollView {
                VStack(alignment: .leading, spacing: 26) {
                    if let details {
                        VStack(alignment: .leading, spacing: 10) {
                            Facts(
                                of: [
                                    title.year.map(String.init), details.minutes.map(t.minutes),
                                    details.age.map(t.age),
                                ] + details.genres.prefix(3).map(t.genre))
                            if let plot = details.plot { Text(plot).foregroundStyle(Tint.quiet) }
                        }
                        .padding(.horizontal, Space.edge)
                        People(details: details)
                    }
                    if !similar.isEmpty { Posters(heading: t(.similar), titles: similar) }
                }
                .padding(.vertical, 10)
            }
            .looks(at: .similar(session.profile.id, title.id))
        }
    }
#endif
