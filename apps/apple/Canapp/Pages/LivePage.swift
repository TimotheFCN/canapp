import SwiftUI

/// What a group of channels is about. Favourites and events are not one of the server's topics.
private enum Topic {
    static let favourites = "favourites"
    static let events = "events"
    /// In the order of a TV guide.
    static let all = [
        "general", "news", "sport", "movies", "kids", "animation", "documentary", "entertainment", "music", "nonstop",
        "other",
    ]
}

/// The channels of a country, by what they are about.
struct LivePage: View {
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @State private var chosenMarket: String?
    @State private var tonight = false
    @State private var wanted: String?
    @State private var from = Words.evening(Clock.present)
    /// The channel with the focus, on a television.
    @State private var near: String?

    private typealias Groups = [(topic: String, channels: [Channel])]

    var body: some View {
        let profile = session.profile
        let market = chosenMarket ?? profile.market
        let normal = cache[.channels(profile.id, market)]
        let special = cache[.channels(profile.id, market, event: true)].value ?? []
        let evening = tonight ? cache[.evening(profile.id, market, from: from)] : nil
        let groups = groups(normal.value ?? [], special, evening?.value)
        let topic = groups.first { $0.topic == wanted } ?? groups.first
        VStack(spacing: 30) {
            #if os(tvOS)
                head(market)
            #endif
            if normal.failed || evening?.failed == true {
                Failed { cache.changed(.channels, .evening) }
            } else if normal.value == nil || (tonight && evening?.value == nil) {
                Color.clear
            } else if let topic {
                content(groups.map(\.topic), topic.topic, topic.channels, evening?.value)
            } else {
                Message(tonight ? t(.nothingTonight) : t(.noChannels), icon: "tv")
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        #if os(iOS)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) { countries(market) }
                Me()
            }
            .safeAreaBar(edge: .top) {
                VStack(spacing: 10) {
                    when.pickerStyle(.segmented).padding(.horizontal, Space.edge)
                    if groups.count > 1 { chips(groups.map(\.topic), topic?.topic) }
                }
                .padding(.bottom, 6)
            }
        #endif
        .room(light(topic?.channels), or: profile.colour)
        .pageName(t(.live))
        .looks(at: .markets)
        .looks(at: .channels(profile.id, market))
        .looks(at: .channels(profile.id, market, event: true))
        .looks(at: tonight ? .evening(profile.id, market, from: from) : nil)
        // It stays, also when a first favourite comes before it. Events can be known before the channels.
        .onChange(of: normal.value == nil ? nil : topic?.topic, initial: true) { _, first in
            if wanted == nil { wanted = first }
        }
    }

    private func light(_ channels: [Channel]?) -> URL? {
        guard ThisDevice.isTV, let channel = channels?.first(where: { $0.id == near }) else { return nil }
        return session.server.logo(channel.title, for: session.profile.id)
    }

    private func groups(_ all: [Channel], _ special: [Channel], _ evening: [String: [Programme]]?) -> Groups {
        let shown = tonight ? all.filter { evening?[$0.id]?.isEmpty == false } : all
        let byTopic = Dictionary(grouping: shown) { $0.topic.flatMap { Topic.all.contains($0) ? $0 : nil } ?? "other" }
        return [(Topic.favourites, shown.filter(\.favourite))]
            .appending(contentsOf: Topic.all.map { ($0, byTopic[$0] ?? []) })
            .appending(contentsOf: [(Topic.events, tonight ? [] : special)])
            .filter { !$0.1.isEmpty }
    }

    private func name(_ topic: String) -> String {
        switch topic {
        case Topic.favourites: t(.favourites)
        case Topic.events: t(.events)
        default: t.genre(topic)
        }
    }

    private var when: some View {
        Picker(t(.live), selection: $tonight) {
            Text(t(.now)).tag(false)
            Text(t(.tonight)).tag(true)
        }
    }

    @ViewBuilder private func countries(_ market: String) -> some View {
        let all = (cache[.markets].value ?? []).filter { $0.titles > 0 || $0.id == market }
        if all.count > 1 {
            let sorted = all.filter { $0.id != "other" } + all.filter { $0.id == "other" }
            Menu {
                Picker(
                    t(.country),
                    selection: Binding {
                        market
                    } set: {
                        chosenMarket = $0
                    }
                ) {
                    ForEach(sorted, id: \.id) { Text(t.market($0.id)).tag($0.id) }
                }
            } label: {
                Label(t.market(market), systemImage: "globe")
            }
            .accessibilityLabel(t(.country))
            .accessibilityValue(t.market(market))
        }
    }

    #if os(tvOS)
        private func head(_ market: String) -> some View {
            HStack(spacing: 30) {
                Chips(
                    choices: [Choice(id: false, text: t(.now)), Choice(id: true, text: t(.tonight))], chosen: tonight
                ) { tonight = $0 }
                countries(market).font(.button)
            }
        }

        /// What channels are about on the left, beside it the channels, and what is on the one with the focus.
        private func content(
            _ topics: [String], _ topic: String, _ channels: [Channel], _ evening: [String: [Programme]]?
        ) -> some View {
            HStack(alignment: .top, spacing: 40) {
                Topics(topics: topics, chosen: topic, name: name) { wanted = $0 }.frame(width: 360)
                ScrollView {
                    LazyVStack(spacing: 6) {
                        ForEach(channels) { ChannelButton(channel: $0, evening: evening?[$0.id], near: $near) }
                    }
                    .padding(.vertical, 10)
                }
                .scrollIndicators(.hidden)
                .id("\(topic) \(tonight)")
                .focusSection()
                if let shown = channels.first(where: { $0.id == near }) ?? channels.first {
                    About(channel: shown, programme: evening?[shown.id]?.first ?? shown.now)
                        .frame(width: 480)
                        .focusSection()
                }
            }
        }
    #else
        private func chips(_ topics: [String], _ topic: String?) -> some View {
            Chips(choices: topics.map { Choice(id: $0, text: name($0)) }, chosen: topic) { wanted = $0 }
        }

        private func content(
            _ topics: [String], _ topic: String, _ channels: [Channel], _ evening: [String: [Programme]]?
        ) -> some View {
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 330), spacing: 16)], spacing: 2) {
                    ForEach(channels) { ChannelButton(channel: $0, evening: evening?[$0.id], near: $near) }
                }
                .padding(.horizontal, Space.edge - 10)
                .padding(.vertical, 8)
            }
            // Another list starts at its top.
            .id("\(topic) \(tonight)")
        }
    #endif
}

extension Array {
    fileprivate func appending(contentsOf more: [Element]) -> [Element] { self + more }
}

#if os(tvOS)
    /// The channels follow the focus, once it rests.
    private struct Topics: View {
        let topics: [String]
        let chosen: String
        let name: (String) -> String
        let choose: (String) -> Void
        @FocusState private var near: String?

        var body: some View {
            ScrollView {
                LazyVStack(spacing: 6) {
                    ForEach(topics, id: \.self) { topic in
                        Button {
                            choose(topic)
                        } label: {
                            Text(name(topic)).font(.button).lineLimit(1)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.horizontal, 24).padding(.vertical, 18)
                        }
                        .buttonStyle(LineStyle(chosen: topic == chosen))
                        .focused($near, equals: topic)
                    }
                }
                .padding(.vertical, 10)
            }
            .scrollIndicators(.hidden)
            .focusSection()
            .defaultFocus($near, chosen, priority: .userInitiated)
            .task(id: near) {
                try? await Task.sleep(for: .milliseconds(160))
                if !Task.isCancelled, let near { choose(near) }
            }
        }
    }

    /// What is on, and what else can be done with the channel.
    private struct About: View {
        let channel: Channel
        let programme: Programme?
        @Environment(Navigator.self) private var navigator
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some View {
            let now = Clock.present
            let title = channel.title
            VStack(alignment: .leading, spacing: 16) {
                Text(programme?.title ?? title.name).font(.heading).lineLimit(3)
                if let programme {
                    Text("\(t.time(programme.start)) – \(t.time(programme.stop))").font(.small).quiet()
                    if programme.when(now) == .on { OnAir(programme: programme) }
                    if let subtitle = programme.subtitle { Text(subtitle).font(.name).lineLimit(2) }
                    if let text = programme.description { Text(text).font(.small).quiet().lineLimit(7) }
                }
                if programme == channel.now, let next = channel.next {
                    Text("\(t.time(next.start))  \(next.title)").font(.small).quiet().lineLimit(1)
                }
                VStack(spacing: 16) {
                    if let programme, programme.when(now) == .on, programme.kept(days: channel.replayDays, now) {
                        Button {
                            navigator.watch(Watching(title: title, at: programme.start + 1))
                        } label: {
                            Act(t(.fromStart), "arrow.counterclockwise").frame(maxWidth: .infinity)
                        }
                    }
                    if title.guide != nil {
                        Button {
                            navigator.open(.channel(title))
                        } label: {
                            Act(t(.guide), "calendar").frame(maxWidth: .infinity)
                        }
                    }
                    Button {
                        session.favourite(title.id, !channel.favourite)
                    } label: {
                        Act(t(.favourites), channel.favourite ? "star.fill" : "star").frame(maxWidth: .infinity)
                    }
                }
                .buttonStyle(.glass)
                .padding(.top, 14)
            }
            .padding(.top, 10)
        }
    }
#endif

private struct ChannelButton: View {
    let channel: Channel
    /// What is on tonight, if that is the question.
    let evening: [Programme]?
    @Binding var near: String?
    @Environment(Navigator.self) private var navigator
    @Environment(Session.self) private var session
    @Environment(\.words) private var t
    @FocusState private var focused: Bool

    var body: some View {
        let title = channel.title
        Button {
            if evening == nil { navigator.open(title) } else { navigator.open(.channel(title)) }
        } label: {
            ChannelLine(channel: channel, evening: evening)
        }
        .buttonStyle(LineStyle())
        .focused($focused)
        .onChange(of: focused) { if focused { near = title.id } }
        .contextMenu {
            Button(t(.watchLive), systemImage: "play") { navigator.open(title) }
            if let now = channel.now, now.kept(days: channel.replayDays, Clock.present) {
                Button(t(.fromStart), systemImage: "arrow.counterclockwise") {
                    navigator.watch(Watching(title: title, at: now.start + 1))
                }
            }
            if title.guide != nil {
                Button(t(.guide), systemImage: "calendar") { navigator.open(.channel(title)) }
            }
            Button(
                channel.favourite ? t(.removeFavourite) : t(.addFavourite),
                systemImage: channel.favourite ? "star.slash" : "star"
            ) { session.favourite(title.id, !channel.favourite) }
        }
    }
}

struct ChannelLine: View {
    let channel: Channel
    var evening: [Programme]?
    @Environment(\.words) private var t

    var body: some View {
        let tv = ThisDevice.isTV
        HStack(spacing: tv ? 28 : 14) {
            ChannelLogo(channel: channel.title, small: true).frame(width: tv ? 150 : 82, height: tv ? 88 : 50)
            VStack(alignment: .leading, spacing: tv ? 5 : 3) {
                if let evening {
                    Text(channel.title.name).font(.small).quiet()
                    ForEach(evening.prefix(2)) { programme in
                        HStack(alignment: .firstTextBaseline, spacing: 10) {
                            Text(t.time(programme.start)).font(.small).monospacedDigit().quiet()
                            Text(programme.title).font(.name)
                        }
                    }
                } else {
                    Text(channel.now?.title ?? channel.title.name).font(.name)
                    Text(channel.now.map { "\(channel.title.name), \(t(.until(t.time($0.stop))))" } ?? t(.noGuide))
                        .font(.small).quiet()
                }
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            if channel.favourite { Image(systemName: "star.fill").imageScale(.small).quiet() }
        }
        .padding(10)
        .accessibilityElement(children: .combine)
    }
}
