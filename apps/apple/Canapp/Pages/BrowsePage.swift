import SwiftUI

/// All the films, or all the series.
struct BrowsePage: View {
    @State private var choice: Browsing
    /// Asking for what follows.
    @State private var growing = false
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session
    @Environment(\.words) private var t

    init(_ choice: Browsing) {
        _choice = State(initialValue: choice)
    }

    var body: some View {
        let profile = session.profile.id
        let genres = cache[.genres(profile, choice.kind)].value ?? []
        let platforms = cache[.platforms(profile, choice.kind)].value ?? []
        let query = Query.browse(profile, choice)
        let titles = cache[query]
        let platform = platforms.first { $0.id == choice.platform }
        SwiftUI.Group {
            if titles.failed {
                Failed { cache.changed(.browse) }
            } else {
                ScrollView {
                    if ThisDevice.isTV { filters(genres, platforms).padding(.bottom, 40) }
                    if let found = titles.value {
                        if found.isEmpty { Message(t(.nothingHere), icon: "magnifyingglass").padding(.top, 80) }
                        grid(found, query)
                    }
                }
                .scrollClipDisabled(ThisDevice.isTV)
                // Another list starts at its top.
                .id(choice)
            }
        }
        .room(platform?.logo.flatMap(URL.init(string:)), or: session.profile.colour)
        .pageName(choice.kind == .movie ? t(.films) : t(.series))
        #if os(iOS)
            .safeAreaBar(edge: .top) { filters(genres, platforms) }
        #endif
        .looks(at: .genres(profile, choice.kind))
        .looks(at: .platforms(profile, choice.kind))
        .looks(at: query)
    }

    private func grid(_ titles: [Title], _ query: Query<[Title]>) -> some View {
        let columns =
            ThisDevice.isTV
            ? [GridItem](repeating: GridItem(.flexible(), spacing: 44, alignment: .top), count: 6)
            : [GridItem(.adaptive(minimum: Space.poster * 0.9, maximum: 170), spacing: Space.cards, alignment: .top)]
        return LazyVGrid(columns: columns, spacing: ThisDevice.isTV ? 56 : 18) {
            ForEach(Array(titles.enumerated()), id: \.element.id) { i, title in
                Poster(title: title)
                    .onAppear { if i >= titles.count - 30 { grow(titles, query) } }
            }
        }
        .padding(.horizontal, Space.edge)
        .padding(.vertical, 10)
    }

    private func grow(_ titles: [Title], _ query: Query<[Title]>) {
        guard !growing, titles.count % pageSize == 0 else { return }
        growing = true
        Task {
            let next = Query.browse(session.profile.id, choice, from: titles.count).call
            // If it fails, the next card that appears asks again.
            if let more = try? await session.server.ask(next) {
                let known = Set(titles.map(\.id))
                cache.put(titles + more.filter { !known.contains($0.id) }, for: query)
            }
            growing = false
        }
    }

    private func filters(_ genres: [Group], _ platforms: [Platform]) -> some View {
        ScrollView(.horizontal) {
            HStack(spacing: ThisDevice.isTV ? 24 : 8) {
                Filter(
                    name: t(.genre), chosen: $choice.genre,
                    choices: genres.map { Choice(id: $0.id, text: t.genre($0.id)) })
                if !platforms.isEmpty {
                    Filter(
                        name: t(.platform), chosen: $choice.platform,
                        choices: platforms.map { Choice(id: $0.id, text: $0.name) })
                }
                Menu {
                    Picker(t(.sortBy), selection: $choice.sort) {
                        ForEach([Sort.popular, .recent, .name], id: \.self) { Text(text($0)).tag($0) }
                    }
                } label: {
                    Act(text(choice.sort), "arrow.up.arrow.down")
                }
                .buttonStyle(.glass)
            }
            .padding(.horizontal, Space.edge)
            .padding(.vertical, ThisDevice.isTV ? 0 : 4)
        }
        .scrollIndicators(.hidden)
        .scrollClipDisabled()
        #if os(tvOS)
            .focusSection()
        #endif
    }

    private func text(_ sort: Sort) -> String {
        switch sort {
        case .popular: t(.popular)
        case .recent: t(.recent)
        case .name: t(.alphabetical)
        }
    }
}

/// One of many, or all.
private struct Filter<ID: Hashable>: View {
    let name: String
    @Binding var chosen: ID?
    let choices: [Choice<ID>]
    @Environment(\.words) private var t

    var body: some View {
        Menu {
            Picker(name, selection: $chosen) {
                Text(t(.all)).tag(ID?.none)
                ForEach(choices) { Text($0.text).tag(ID?.some($0.id)) }
            }
        } label: {
            Act(choices.first { $0.id == chosen }?.text ?? name, opens: true)
        }
        .buttonStyle(.glass)
        .accessibilityLabel(name)
        .accessibilityValue(choices.first { $0.id == chosen }?.text ?? t(.all))
    }
}
