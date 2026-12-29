#if os(iOS)
    import SwiftUI

    extension Downloads {
        /// Of several together. Nothing if there are none.
        func stage(_ ones: [Saved]) -> Stage? {
            let stages = ones.map(stage)
            if stages.isEmpty { return nil }
            if let trouble = stages.first(where: \.isTrouble) { return trouble }
            if stages.allSatisfy({ $0 == .ready }) { return .ready }
            let all = stages.map(\.share).reduce(0, +) / Double(stages.count)
            return all > 0 ? .coming(all) : .waiting
        }

        /// What they take. Until they are here, nobody knows exactly.
        func size(_ ones: [Saved], _ t: Words) -> String? {
            let size = size(ones)
            return size == 0 ? nil : stage(ones) == .ready ? t.size(size) : t.about(size)
        }
    }

    extension Downloads.Stage {
        var isTrouble: Bool { [.full, .cramped, .unavailable].contains(self) }

        var share: Double {
            if case .coming(let share) = self { return share }
            return self == .ready ? 1 : 0
        }

        func text(_ t: Words) -> String {
            switch self {
            case .waiting: t(.downloadWaiting)
            case .coming(let share): "\(Int(share * 100)) %"
            case .ready: t(.downloaded)
            case .full: t(.serverFull)
            case .cramped: t(.deviceFull)
            case .unavailable: t(.downloadUnavailable)
            }
        }
    }

    /// How far a download is, as small as an icon.
    struct StageIcon: View {
        let stage: Downloads.Stage?

        var body: some View {
            switch stage {
            case nil: Image(systemName: "arrow.down")
            case .waiting: Image(systemName: "clock")
            case .coming(let share):
                Circle().stroke(.primary.opacity(0.3), lineWidth: 2.5)
                    .overlay {
                        Circle().trim(from: 0, to: share).stroke(
                            .primary, style: .init(lineWidth: 2.5, lineCap: .round)
                        )
                        .rotationEffect(.degrees(-90))
                    }
                    .frame(width: 15, height: 15)
            case .ready: Image(systemName: "checkmark")
            case .full, .cramped, .unavailable: Image(systemName: "exclamationmark")
            }
        }
    }

    /// Removes or stops what is kept, after asking.
    private struct Removing: ViewModifier {
        let ones: [Saved]
        @Binding var asked: Bool
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        func body(content: Content) -> some View {
            let here = ones.allSatisfy { session.downloads.stage($0) == .ready }
            let failed = ones.filter { session.downloads.stage($0).isTrouble }
            content.confirmationDialog(t(.downloads), isPresented: $asked) {
                if !failed.isEmpty { Button(t(.retry)) { failed.forEach(session.downloadAgain) } }
                Button(here ? t(.removeDownload) : t(.cancelDownload), role: .destructive) {
                    session.downloads.remove(ones)
                }
                Button(t(.cancel), role: .cancel) {}
            } message: {
                if let failed = failed.first { Text(session.downloads.stage(failed).text(t)) }
            }
        }
    }

    extension View {
        func removes(_ ones: [Saved], asked: Binding<Bool>) -> some View {
            modifier(Removing(ones: ones, asked: asked))
        }
    }

    // MARK: - The ways in

    /// What is kept of what a button is about, and what pressing it does.
    struct Keeping {
        let kept: [Saved]
        /// Everything is there to choose from.
        let isReady: Bool
        /// Opens what there is to choose, or asks whether to remove what is kept.
        let press: () -> Void
    }

    /// Gives a way to keep something to what is in it.
    struct Keeper<Content: View>: View {
        let title: Title
        let page: Page?
        /// Those it is about: chosen already in what opens. None for a film, or a whole series.
        var episodes: [EpisodeCard] = []
        @ViewBuilder let content: (Keeping) -> Content
        @Environment(Cache.self) private var cache
        @Environment(Session.self) private var session
        @State private var choosing = false
        @State private var removing = false

        var body: some View {
            let series = title.kind == .series
            let all = series ? cache[.episodes(session.profile.id, title.id)].value?.episodes ?? [] : []
            let mine = session.downloads.of(session.profile.id).filter { $0.title.id == title.id }
            let kept = episodes.isEmpty ? mine : mine.filter { one in episodes.contains { $0.place == one.place } }
            // Of a whole series, there may be more to choose.
            let over = !kept.isEmpty && (!series || kept.count == episodes.count)
            let ready = over || (page?.versions.isEmpty == false && (!series || !all.isEmpty))
            content(
                Keeping(kept: kept, isReady: ready) { if over { removing = true } else { choosing = true } }
            )
            .removes(kept, asked: $removing)
            .sheet(isPresented: $choosing) {
                let next = upNext(all, watched: page?.watched ?? [])?.episode.season
                let places = Set(episodes.map(\.place)).subtracting(kept.map(\.place))
                let season = episodes.first?.season ?? next ?? 0
                DownloadSheet(title: title, page: page, episodes: all, season: season, chosen: places)
            }
        }
    }

    /// Of a film or series.
    struct DownloadButton: View {
        let title: Title
        let page: Page?
        /// One of several that share a line.
        var tile = false
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some View {
            Keeper(title: title, page: page) { keeping in
                let stage = session.downloads.stage(keeping.kept)
                let count = title.kind == .series && stage == .ready ? keeping.kept.count : 0
                let text = count > 0 ? t(.episodesDownloaded(count)) : stage?.text(t) ?? t(.download)
                Button(action: keeping.press) {
                    if tile {
                        let short = count > 0 ? t(.countEpisodes(count)) : stage?.isTrouble == true ? t(.failed) : text
                        Tile(text: short) { StageIcon(stage: stage) }
                    } else {
                        HStack(spacing: 8) {
                            StageIcon(stage: stage)
                            Text(text).lineLimit(1).monospacedDigit()
                        }
                        .font(.button)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 5)
                    }
                }
                .disabled(!keeping.isReady)
                .accessibilityLabel(text)
            }
        }
    }

    /// Of a season, beside its heading.
    struct SeasonDownload: View {
        let title: Title
        let episodes: [EpisodeCard]
        let page: Page?
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some View {
            Keeper(title: title, page: page, episodes: episodes) { keeping in
                let stage = keeping.kept.count == episodes.count ? session.downloads.stage(keeping.kept) : nil
                Button(action: keeping.press) {
                    HStack(spacing: 7) {
                        StageIcon(stage: stage)
                        Text(stage?.text(t) ?? t(.downloadSeason)).lineLimit(1).monospacedDigit()
                    }
                    .font(.name)
                    .padding(.horizontal, 4)
                    .padding(.vertical, 2)
                }
                .buttonStyle(.glass)
                .disabled(!keeping.isReady)
            }
        }
    }

    /// Of an episode: what a long press on its card offers, and how far it is once it is kept.
    struct KeepsEpisode: ViewModifier {
        let title: Title
        let episode: EpisodeCard
        let page: Page?
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        func body(content: Content) -> some View {
            Keeper(title: title, page: page, episodes: [episode]) { keeping in
                let stage = session.downloads.stage(keeping.kept)
                content
                    .overlay(alignment: .topTrailing) {
                        if let stage {
                            StageIcon(stage: stage).font(.small.weight(.bold)).foregroundStyle(Tint.text)
                                .frame(width: 26, height: 26)
                                .background(.black.opacity(0.6), in: .circle)
                                .padding(7)
                                .allowsHitTesting(false)
                                .accessibilityLabel(stage.text(t))
                        }
                    }
                    .contextMenu {
                        if let stage {
                            Button(
                                stage == .ready ? t(.removeDownload) : t(.cancelDownload), systemImage: "trash",
                                role: .destructive, action: keeping.press)
                        } else {
                            Button(t(.download), systemImage: "arrow.down", action: keeping.press)
                                .disabled(!keeping.isReady)
                        }
                    }
            }
        }
    }

    // MARK: - What to keep

    /// Which quality, which episodes, and what that takes.
    private struct DownloadSheet: View {
        let title: Title
        let page: Page?
        /// Of a series, all.
        let episodes: [EpisodeCard]
        /// The one that is shown.
        @State var season: Int
        @State var chosen: Set<EpisodeCard.Place>
        @State private var language: String?
        @State private var version: Int?
        /// Whose other versions are shown.
        @State private var open: Quality??
        @State private var free = Disk.free
        @Environment(Session.self) private var session
        @Environment(\.words) private var t
        @Environment(\.dismiss) private var dismiss

        private var series: Bool { title.kind == .series }

        var body: some View {
            let playable = (page?.versions ?? []).filter { $0.videoCodec.map(ThisDevice.codecs.contains) != false }
            let offer = Offer(playable, home: session.profile.market, t)
            let kept = session.downloads.of(session.profile.id).filter { $0.title.id == title.id }
            // The episodes of a series are alike.
            let before = kept.last?.version
            let language = language ?? before.flatMap(offer.language) ?? offer.languages.first ?? ""
            let mine = offer.versions(in: language)
            let picked = mine.first { $0.id == version } ?? mine.first { $0.id == before } ?? best(of: mine)
            Panel(title: t(.download), detents: series ? [.large] : [.medium, .large]) {
                Text(title.name).font(.heading).padding(.horizontal, Space.edge).padding(.vertical, 12)
                if offer.languages.count > 1 {
                    Chips(choices: offer.languages.map { Choice(id: $0, text: $0) }, chosen: language) {
                        self.language = $0
                        version = nil
                        open = nil
                    }
                    .padding(.bottom, 6)
                }
                ForEach(offer.qualities(in: language), id: \.self) { quality in
                    let same = mine.filter { $0.quality == quality }
                    let opened = open == .some(quality) || same.dropFirst().contains { $0.id == picked?.id }
                    ForEach(Array(same.prefix(opened ? same.count : 1).enumerated()), id: \.element.id) { i, one in
                        let name = quality.map(t.quality) ?? t(.otherVersion)
                        Pick(
                            text: i > 0 ? "\(name), \(t(.nthVersion(i + 1)))" : name,
                            more: offer.detail(one, rate: false),
                            size: bytes(one.weight, minutes: length).map {
                                series ? t(.perEpisode(t.about($0))) : t.about($0)
                            },
                            chosen: one.id == picked?.id
                        ) { version = one.id }
                    }
                    if same.count > 1, !opened {
                        Line(text: t(.others(same.count - 1)), icon: "chevron.down") { open = .some(quality) }
                    }
                }
                if series { list(kept, weight: picked?.weight ?? 0) }
            }
            .safeAreaBar(edge: .bottom) { foot(picked) }
        }

        /// More than this screen shows only takes room.
        private func best(of versions: [Version]) -> Version? {
            let screen = ThisDevice.screen
            let fits = { (one: Version) in one.quality.map { Quality.lowest($0, screen) == $0 } ?? true }
            return versions.first(where: fits) ?? versions.first
        }

        /// In minutes: of the film, or of a usual episode.
        private var length: Int? {
            if !series { return page?.details.minutes }
            let known = episodes.compactMap(\.minutes).filter { $0 > 0 }
            return known.isEmpty ? nil : known.reduce(0, +) / known.count
        }

        private func size(_ weight: Int, _ places: some Collection<EpisodeCard>) -> Int? {
            let minutes = places.compactMap { ($0.minutes ?? 0) > 0 ? $0.minutes : length }.reduce(0, +)
            return bytes(weight, minutes: minutes)
        }

        // MARK: Episodes

        @ViewBuilder
        private func list(_ kept: [Saved], weight: Int) -> some View {
            let numbers = seasons(of: episodes)
            let here = episodes.filter { $0.season == season }
            let missing = here.filter { one in !kept.contains { $0.place == one.place } }
            let places = Set(missing.map(\.place))
            let whole = !places.isEmpty && chosen.isSuperset(of: places)
            Text(t(.episodes)).font(.heading).padding(.horizontal, Space.edge).padding(.top, 22).padding(.bottom, 8)
            if numbers.count > 1 {
                Chips(choices: numbers.map { Choice(id: $0, text: t.season($0)) }, chosen: season) { season = $0 }
                    .padding(.bottom, 6)
            }
            if missing.count > 1 {
                Pick(
                    text: t(.wholeSeason), more: t(.countEpisodes(missing.count)),
                    size: size(weight, missing).map(t.about), chosen: whole, several: true
                ) {
                    if whole { chosen.subtract(places) } else { chosen.formUnion(places) }
                }
                Divider().padding(.horizontal, Space.edge)
            }
            LazyVStack(spacing: 0) {
                ForEach(here) { episode in
                    EpisodeRow(
                        episode: episode, saved: kept.first { $0.place == episode.place },
                        size: size(weight, [episode]), chosen: chosen.contains(episode.place)
                    ) {
                        if chosen.remove(episode.place) == nil { chosen.insert(episode.place) }
                    }
                }
            }
        }

        // MARK: The one thing to do

        private func foot(_ picked: Version?) -> some View {
            let wanted = episodes.filter { chosen.contains($0.place) }
            let all = picked.flatMap { series ? size($0.weight, wanted) : bytes($0.weight, minutes: length) }
            let left = free - session.downloads.expected
            let fits = (all ?? 0) < left
            let what = wanted.isEmpty ? t(.download) : t(.downloadEpisodes(wanted.count))
            return VStack(spacing: 10) {
                Label(
                    fits ? t(.spaceLeft(t.size(max(left, 0)))) : t(.deviceFull),
                    systemImage: fits ? "internaldrive" : "exclamationmark.triangle"
                )
                .font(.small).foregroundStyle(fits ? Tint.quiet : Tint.alert)
                Button {
                    guard let picked else { return }
                    session.download(title, wanted, in: picked, minutes: series ? nil : length)
                    dismiss()
                } label: {
                    Act([what, all.map(t.about)].compactMap(\.self).joined(separator: "  ·  "), main: true)
                        .frame(maxWidth: .infinity)
                }
                .main()
                .disabled(picked == nil || (series && wanted.isEmpty))
            }
            .padding(.horizontal, Space.edge)
            .padding(.vertical, 12)
            .frame(maxWidth: 560)
            .frame(maxWidth: .infinity)
        }
    }

    /// One of a few, with what it takes.
    private struct Pick: View {
        let text: String
        let more: String
        let size: String?
        let chosen: Bool
        /// Others can be chosen with it.
        var several = false
        let press: () -> Void

        var body: some View {
            Button(action: press) {
                HStack(spacing: 14) {
                    Tick(chosen: chosen, several: several)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(text).font(.button)
                        if !more.isEmpty { Text(more).font(.small).quiet() }
                    }
                    Spacer(minLength: 0)
                    if let size { Text(size).font(.name).monospacedDigit().quiet() }
                }
                .multilineTextAlignment(.leading)
                .padding(.horizontal, Space.edge)
                .padding(.vertical, 10)
                .frame(minHeight: 52)
            }
            .buttonStyle(LineStyle())
            .accessibilityAddTraits(chosen ? .isSelected : [])
        }
    }

    private struct Tick: View {
        let chosen: Bool
        let several: Bool

        var body: some View {
            Image(systemName: chosen ? (several ? "checkmark.circle.fill" : "largecircle.fill.circle") : "circle")
                .font(.system(size: 22))
                .foregroundStyle(chosen ? Tint.lamp : Tint.quiet)
                .frame(width: 24)
        }
    }

    private struct EpisodeRow: View {
        let episode: EpisodeCard
        /// Kept already.
        let saved: Saved?
        let size: Int?
        let chosen: Bool
        let press: () -> Void
        @Environment(Session.self) private var session
        @Environment(\.words) private var t
        @State private var removing = false

        var body: some View {
            let stage = saved.map(session.downloads.stage)
            Button {
                if saved == nil { press() } else { removing = true }
            } label: {
                HStack(spacing: 14) {
                    if let stage {
                        StageIcon(stage: stage).font(.name).foregroundStyle(Tint.quiet).frame(width: 24)
                    } else {
                        Tick(chosen: chosen, several: true)
                    }
                    Picture(episode.image, .small).frame(width: 96, height: 54).rounded()
                    VStack(alignment: .leading, spacing: 2) {
                        Text(episode.name.map { "\(episode.number). \($0)" } ?? t(.episode(episode.number)))
                            .font(.name).lineLimit(2)
                        Text(more(stage)).font(.small).monospacedDigit().quiet()
                    }
                    Spacer(minLength: 0)
                }
                .multilineTextAlignment(.leading)
                .padding(.horizontal, Space.edge)
                .padding(.vertical, 7)
            }
            .buttonStyle(LineStyle())
            .accessibilityAddTraits(chosen ? .isSelected : [])
            .removes(saved.map { [$0] } ?? [], asked: $removing)
        }

        private func more(_ stage: Downloads.Stage?) -> String {
            let length = episode.minutes.flatMap { $0 > 0 ? t.minutes($0) : nil }
            guard let saved, let stage else {
                return [length, size.map(t.about)].compactMap(\.self).joined(separator: "  ·  ")
            }
            return [stage.text(t), session.downloads.size([saved], t)].compactMap(\.self)
                .joined(separator: "  ·  ")
        }
    }
#endif
