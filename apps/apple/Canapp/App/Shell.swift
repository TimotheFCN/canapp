import SwiftUI

/// The pages, and the ways to them.
struct Shell: View {
    let session: Session
    @State private var navigator: Navigator
    @Environment(\.words) private var t
    @Environment(\.scenePhase) private var phase

    init(session: Session) {
        self.session = session
        _navigator = State(initialValue: Navigator(theatre: Theatre(session: session)))
    }

    #if os(iOS)
        /// How often to hear about the downloads: nothing while nobody looks, or nothing can come.
        private var pace: Duration? {
            if phase != .active || !session.isConnected { return nil }
            if session.isAway { return .seconds(10) }
            return session.downloads.coming(for: session.profile.id) > 0 ? .seconds(3) : .seconds(300)
        }
    #endif

    var body: some View {
        TabView(selection: $navigator.place) {
            Tab(t(.home), systemImage: "house", value: Place.home) { Pages(place: .home) { HomePage() } }
            // Nothing says which channels are for children.
            if !session.profile.child {
                Tab(t(.live), systemImage: "tv", value: Place.live) { Pages(place: .live) { LivePage() } }
            }
            Tab(t(.films), systemImage: "film", value: Place.films) {
                Pages(place: .films) { BrowsePage(Browsing(kind: .movie)) }
            }
            Tab(t(.series), systemImage: "rectangle.stack", value: Place.series) {
                Pages(place: .series) { BrowsePage(Browsing(kind: .series)) }
            }
            Tab(t(.search), systemImage: "magnifyingglass", value: Place.search, role: .search) {
                Pages(place: .search) { SearchPage() }
            }
            #if os(tvOS)
                Tab(session.profile.name, systemImage: "person.crop.circle", value: Place.settings) {
                    SettingsPage()
                }
            #endif
        }
        #if os(iOS)
            .tabViewStyle(.sidebarAdaptable)
            .tabBarMinimizeBehavior(.onScrollDown)
            .task(id: pace) {
                guard let pace else { return }
                while !Task.isCancelled {
                    await session.agree()
                    try? await Task.sleep(for: pace)
                }
            }
        #endif
        .fullScreenCover(isPresented: Bindable(navigator.theatre).shown) { PlayerPage(theatre: navigator.theatre) }
        .environment(navigator)
        .environment(session)
        .environment(session.cache)
        .onChange(of: phase) {
            switch phase {
            case .background: navigator.theatre.leave()
            case .active: navigator.theatre.back()
            default: break
            }
        }
    }
}

/// A place, and the pages opened from it.
private struct Pages<Root: View>: View {
    let place: Place
    @ViewBuilder let root: Root
    @Environment(Navigator.self) private var navigator

    private var path: Binding<[Route]> {
        Binding {
            navigator.paths[place] ?? []
        } set: {
            navigator.paths[place] = $0
        }
    }

    var body: some View {
        NavigationStack(path: path) {
            root
                #if os(iOS)
                    // It stays in the corner: the page about channels puts its own button before it.
                    .toolbar {
                        if place == .home { ToDownloads() }
                        if place != .live { Me() }
                    }
                #endif
                .navigationDestination(for: Route.self) { route in
                    switch route {
                    case .about(let title): AboutPage(known: title)
                    case .channel(let channel): ChannelPage(channel: channel)
                    case .platform(let platform): PlatformPage(platform: platform)
                    case .browse(let choice): BrowsePage(choice)
                    case .downloads:
                        #if os(iOS)
                            DownloadsPage()
                        #endif
                    case .downloaded(let title):
                        #if os(iOS)
                            DownloadedSeries(title: title)
                        #endif
                    }
                }
        }
    }
}

#if os(iOS)
    /// To what is on this device, with how much is still on its way.
    private struct ToDownloads: ToolbarContent {
        @Environment(Navigator.self) private var navigator
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some ToolbarContent {
            ToolbarItem(placement: .topBarTrailing) {
                Button(t(.downloads), systemImage: "arrow.down.circle") { navigator.open(.downloads) }.tint(.white)
                    .badge(session.downloads.coming(for: session.profile.id))
            }
        }
    }

    /// Who watches, which leads to what they prefer.
    struct Me: ToolbarContent {
        @State private var open = false
        @Environment(Session.self) private var session
        @Environment(\.words) private var t

        var body: some ToolbarContent {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    open = true
                } label: {
                    Avatar(name: session.profile.name, colour: session.profile.colour, size: 32)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t(.settings))
                .sheet(isPresented: $open) {
                    NavigationStack { SettingsPage() }.replies(to: session.account, above: true)
                }
            }
            .sharedBackgroundVisibility(.hidden)
        }
    }
#endif

/// Keeps an answer up to date while a page is there.
private struct Looks<Value: Decodable & Sendable>: ViewModifier {
    let query: Query<Value>?
    @Environment(Cache.self) private var cache

    func body(content: Content) -> some View {
        content.task(id: query?.key) { if let query { await cache.look(at: query) } }
    }
}

#if os(iOS)
    /// Beside the buttons, not under them: a large title there moves with the page, over what the page keeps in place
    /// below the bar.
    private struct PageName: ViewModifier {
        let name: String
        /// Opened from another page. Beside the way back, there is no room for a large one.
        @Environment(\.isPresented) private var opened

        func body(content: Content) -> some View {
            content.navigationTitle(name).toolbarTitleDisplayMode(opened ? .inline : .inlineLarge)
        }
    }
#endif

extension View {
    func looks<Value>(at query: Query<Value>?) -> some View { modifier(Looks(query: query)) }

    /// The name of a page, in the bar where there is one.
    func pageName(_ name: String) -> some View {
        #if os(tvOS)
            self
        #else
            modifier(PageName(name: name))
        #endif
    }
}
