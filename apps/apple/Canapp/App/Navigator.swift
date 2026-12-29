import SwiftUI

/// The places one can always go to.
enum Place: Hashable {
    case home, live, films, series, search, settings
}

/// A page inside a place. One about a title is given what its card knew: the name and picture are there at once.
enum Route: Hashable {
    case about(Title)
    case channel(Title)
    case platform(Platform)
    case browse(Browsing)
    case downloads
    /// Of a series, what is on this device.
    case downloaded(Title)
}

/// Where one is, and what plays over it.
@Observable
final class Navigator {
    var place = Place.home
    var paths: [Place: [Route]] = [:]
    /// What is looked for.
    var search = ""
    let theatre: Theatre

    init(theatre: Theatre) {
        self.theatre = theatre
    }

    func open(_ route: Route) {
        theatre.shown = false
        if paths[place]?.last != route { paths[place, default: []].append(route) }
    }

    /// What a card leads to.
    func open(_ title: Title) {
        if title.kind == .live { return watch(Watching(title: title)) }
        theatre.session.expect(title)
        // The player may know it a little differently than the page it was opened from.
        if case .about(let last) = paths[place]?.last, last.id == title.id {
            theatre.shown = false
        } else {
            open(.about(title))
        }
    }

    func watch(_ wanted: Watching) { theatre.watch(wanted) }

    func look(for text: String) {
        theatre.shown = false
        search = text
        paths[.search] = []
        place = .search
    }
}
