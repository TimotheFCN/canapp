import SwiftUI

/// What one streaming platform offers, among what can be watched here.
struct PlatformPage: View {
    let platform: Platform
    @Environment(Session.self) private var session
    @Environment(\.words) private var t

    var body: some View {
        Sections {
            HStack(spacing: ThisDevice.isTV ? 36 : 16) {
                PlatformLogo(platform: platform, size: ThisDevice.isTV ? 110 : 56)
                Text(platform.name).font(.page)
            }
            .padding(.horizontal, Space.edge)
            Offered(name: t(.popularFilms), platform: platform.id, kind: .movie, sort: .popular)
            Offered(name: t(.popularSeries), platform: platform.id, kind: .series, sort: .popular)
            Offered(name: t(.newFilms), platform: platform.id, kind: .movie, sort: .recent)
            Offered(name: t(.newSeries), platform: platform.id, kind: .series, sort: .recent)
        }
        .room(platform.logo.flatMap(URL.init(string:)), or: session.profile.colour)
        #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
        #endif
    }
}

/// A line of what a search without words finds.
struct Offered: View {
    let name: String
    var platform: Int?
    let kind: Kind
    var sort = Sort.popular
    @Environment(Navigator.self) private var navigator
    @Environment(Cache.self) private var cache
    @Environment(Session.self) private var session

    var body: some View {
        let query = Query.offered(session.profile.id, kind, platform: platform, sort: sort)
        let titles = cache[query]
        // There even when it is empty: it is what looks.
        ZStack {
            if let found = titles.value {
                if !found.isEmpty {
                    Posters(heading: name, titles: found) {
                        navigator.open(.browse(Browsing(kind: kind, platform: platform, sort: sort)))
                    }
                }
            } else if !titles.failed {
                ShelfWaiting()
            }
        }
        .looks(at: query)
    }
}
