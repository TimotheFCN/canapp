import SwiftUI

/// A picture that can be pressed, with its `name` under it.
struct Card<Pictured: View>: View {
    var ratio: CGFloat = 16 / 9
    var name: String?
    var more: String?
    let open: () -> Void
    @ViewBuilder let picture: Pictured

    var body: some View {
        Button(action: open) {
            #if os(tvOS)
                lit
                words
            #else
                VStack(alignment: .leading, spacing: 7) {
                    lit
                    words
                }
            #endif
        }
        #if os(tvOS)
            // The system's own: the picture comes closer and follows the finger.
            .buttonStyle(.borderless)
        #else
            .buttonStyle(Giving())
        #endif
    }

    private var lit: some View {
        Color.clear.aspectRatio(ratio, contentMode: .fit).overlay { picture }.rounded()
            #if os(tvOS)
                .hoverEffect(.highlight)
            #endif
    }

    @ViewBuilder private var words: some View {
        if let name {
            VStack(alignment: .leading, spacing: 2) {
                Text(name).font(.name).foregroundStyle(Tint.text)
                if let more { Text(more).font(.small).foregroundStyle(Tint.quiet) }
            }
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

#if os(iOS)
    /// Under a finger, it gives way a little.
    private struct Giving: ButtonStyle {
        func makeBody(configuration: Configuration) -> some View {
            configuration.label
                .scaleEffect(configuration.isPressed ? 0.97 : 1)
                .animation(.snappy(duration: 0.18), value: configuration.isPressed)
                .contentShape(.contextMenuPreview, .rect(cornerRadius: Space.round))
        }
    }
#endif

/// A film or series.
struct Poster: View {
    let title: Title
    @Environment(Navigator.self) private var navigator
    var chosen: () -> Void = {}

    var body: some View {
        Card(ratio: 2 / 3, name: title.name, more: title.year.map(String.init)) {
            chosen()
            navigator.open(title)
        } picture: {
            Picture(title.image, .small, name: title.name)
        }
    }
}

/// A channel, and what is on.
struct OnNow: View {
    let channel: Channel
    @Environment(Navigator.self) private var navigator
    @Environment(\.words) private var t

    var body: some View {
        let now = channel.now
        Card(
            name: now?.title ?? channel.title.name,
            more: now.map { "\(channel.title.name), \(t(.until(t.time($0.stop))))" } ?? t(.noGuide)
        ) {
            navigator.open(channel.title)
        } picture: {
            ChannelLogo(channel: channel.title)
                .overlay(alignment: .bottom) { if let now { OnAir(programme: now).padding(Space.round) } }
        }
    }
}

/// How far a programme is.
struct OnAir: View {
    let programme: Programme

    var body: some View {
        TimelineView(.periodic(from: .now, by: 30)) { _ in Bar(share: programme.share(Clock.present)) }
    }
}

/// A line of cards with its heading. `more` leads to the rest of them.
struct Shelf<Item: Identifiable, Content: View>: View {
    var heading: String?
    let items: [Item]
    var width = Space.poster
    /// The card to begin with.
    var start: Item.ID?
    var more: (() -> Void)?
    @ViewBuilder let card: (Item) -> Content
    @Environment(\.words) private var t
    @FocusState private var near: Item.ID?

    var body: some View {
        VStack(alignment: .leading, spacing: ThisDevice.isTV ? 22 : 10) {
            if let heading { Heading(text: heading, more: ThisDevice.isTV ? nil : more) }
            ScrollViewReader { scroll in
                ScrollView(.horizontal) {
                    LazyHStack(alignment: .top, spacing: Space.cards) {
                        ForEach(items) { card($0).frame(width: width).focused($near, equals: $0.id).id($0.id) }
                        if ThisDevice.isTV, let more {
                            // Where one is when nothing was right.
                            Button(action: more) { Act(t(.seeAll)) }.padding(.top, 60)
                        }
                    }
                }
                .contentMargins(.horizontal, Space.edge, for: .scrollContent)
                .scrollIndicators(.hidden)
                .scrollClipDisabled()
                .onAppear { if let start { scroll.scrollTo(start, anchor: .leading) } }
                .onChange(of: start) { if let start { scroll.scrollTo(start, anchor: .leading) } }
            }
            .defaultFocus($near, start)
            #if os(tvOS)
                .focusSection()
            #endif
        }
    }
}

struct Heading: View {
    let text: String
    var more: (() -> Void)?
    @Environment(\.words) private var t

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(text).font(.heading).lineLimit(1).accessibilityAddTraits(.isHeader)
            Spacer()
            if let more {
                Button(action: more) {
                    HStack(spacing: 4) {
                        Text(t(.seeAll))
                        Image(systemName: "chevron.right").imageScale(.small)
                    }
                    .font(.name)
                    .foregroundStyle(Tint.quiet)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, Space.edge)
    }
}

struct Posters: View {
    let heading: String
    let titles: [Title]
    var more: (() -> Void)?
    var chosen: () -> Void = {}

    var body: some View {
        Shelf(heading: heading, items: titles, more: more) { Poster(title: $0, chosen: chosen) }
    }
}
