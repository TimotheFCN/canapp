// Written by packages/api/generate-swift.ts from openapi.json. Do not edit: run `pnpm api`.
// swift-format-ignore-file

import Foundation

nonisolated extension Call where Answer == [AccountCard] {
    static func accounts() -> Self {
        Self("GET", "/api/accounts")
    }
}

nonisolated extension Call where Answer == Account {
    static func addAccount(_ body: NewAccount) -> Self {
        Self("POST", "/api/accounts", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func removeAccount(id: Int) -> Self {
        Self("DELETE", "/api/accounts/\(segment(id))")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func resetAccount(id: Int, _ body: Password) -> Self {
        Self("PUT", "/api/accounts/\(segment(id))/password", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func setRights(id: Int, _ body: Rights) -> Self {
        Self("PUT", "/api/accounts/\(segment(id))/rights", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func shareAccount(id: Int) -> Self {
        Self("POST", "/api/accounts/\(segment(id))/share")
    }
}

nonisolated extension Call where Answer == [Channel] {
    static func channels(profile: Int, market: String, event: Bool? = nil) -> Self {
        Self("GET", "/api/channels", query: [("profile", profile), ("market", market), ("event", event)])
    }
}

nonisolated extension Call where Answer == [Device] {
    static func devices() -> Self {
        Self("GET", "/api/devices")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func approve(_ body: TypedCode) -> Self {
        Self("POST", "/api/devices", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func dismiss(id: Int) -> Self {
        Self("DELETE", "/api/devices/\(segment(id))")
    }
}

nonisolated extension Call where Answer == DoorView {
    static func door() -> Self {
        Self("GET", "/api/door")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func enter(_ body: SignIn) -> Self {
        Self("POST", "/api/door", body: body)
    }
}

nonisolated extension Call where Answer == Code {
    static func askCode() -> Self {
        Self("POST", "/api/door/code")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func collectCode(secret: String) -> Self {
        Self("POST", "/api/door/code/\(segment(secret))")
    }
}

nonisolated extension Call where Answer == [Download] {
    static func download(_ body: NewDownload) -> Self {
        Self("POST", "/api/downloads", body: body)
    }
}

nonisolated extension Call where Answer == [Download] {
    static func kept(_ body: OnDevice) -> Self {
        Self("POST", "/api/downloads/kept", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func removeDownload(id: String) -> Self {
        Self("DELETE", "/api/downloads/\(segment(id))")
    }
}

nonisolated extension Call where Answer == Episodes {
    static func episodes(profile: Int, id: String) -> Self {
        Self("GET", "/api/episodes", query: [("profile", profile), ("id", id)])
    }
}

nonisolated extension Call where Answer == [String: [Programme]] {
    static func evening(profile: Int, market: String, from: Int) -> Self {
        Self("GET", "/api/evening", query: [("profile", profile), ("market", market), ("from", from)])
    }
}

nonisolated extension Call where Answer == Nothing {
    static func keep(profile: Int, id: String) -> Self {
        Self("PUT", "/api/favourite", query: [("profile", profile), ("id", id)])
    }
}

nonisolated extension Call where Answer == Nothing {
    static func unkeep(profile: Int, id: String) -> Self {
        Self("DELETE", "/api/favourite", query: [("profile", profile), ("id", id)])
    }
}

nonisolated extension Call where Answer == [Group] {
    static func genres(profile: Int, kind: Kind) -> Self {
        Self("GET", "/api/genres", query: [("profile", profile), ("kind", kind.rawValue)])
    }
}

nonisolated extension Call where Answer == Home {
    static func home(profile: Int) -> Self {
        Self("GET", "/api/home", query: [("profile", profile)])
    }
}

nonisolated extension Call where Answer == [Group] {
    static func markets() -> Self {
        Self("GET", "/api/markets")
    }
}

nonisolated extension Call where Answer == MetadataState {
    static func metadata() -> Self {
        Self("GET", "/api/metadata")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func connectMetadata(_ body: NewMetadata) -> Self {
        Self("PUT", "/api/metadata", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func disconnectMetadata() -> Self {
        Self("DELETE", "/api/metadata")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func changePassword(_ body: Password) -> Self {
        Self("PUT", "/api/password", body: body)
    }
}

nonisolated extension Call where Answer == [Platform] {
    static func platforms(profile: Int, kind: Kind? = nil) -> Self {
        Self("GET", "/api/platforms", query: [("profile", profile), ("kind", kind?.rawValue)])
    }
}

nonisolated extension Call where Answer == Nothing {
    static func orderPlatforms(_ body: PlatformOrder) -> Self {
        Self("PUT", "/api/platforms", body: body)
    }
}

nonisolated extension Call where Answer == Playing {
    static func play(_ body: Request) -> Self {
        Self("POST", "/api/play", body: body)
    }
}

nonisolated extension Call where Answer == [Profile] {
    static func profiles() -> Self {
        Self("GET", "/api/profiles")
    }
}

nonisolated extension Call where Answer == Profile {
    static func addProfile(_ body: NewProfile) -> Self {
        Self("POST", "/api/profiles", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func closeProfile() -> Self {
        Self("POST", "/api/profiles/close")
    }
}

nonisolated extension Call where Answer == Profile {
    static func changeProfile(id: Int, _ body: NewProfile) -> Self {
        Self("PUT", "/api/profiles/\(segment(id))", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func removeProfile(id: Int) -> Self {
        Self("DELETE", "/api/profiles/\(segment(id))")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func openProfile(id: Int, _ body: Pin) -> Self {
        Self("POST", "/api/profiles/\(segment(id))/open", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func setPin(id: Int, _ body: Pin) -> Self {
        Self("PUT", "/api/profiles/\(segment(id))/pin", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func removePin(id: Int) -> Self {
        Self("DELETE", "/api/profiles/\(segment(id))/pin")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func progress(_ body: Progress) -> Self {
        Self("PUT", "/api/progress", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func forget(profile: Int, id: String) -> Self {
        Self("DELETE", "/api/progress", query: [("profile", profile), ("id", id)])
    }
}

nonisolated extension Call where Answer == Schedule {
    static func schedule(profile: Int, id: String) -> Self {
        Self("GET", "/api/schedule", query: [("profile", profile), ("id", id)])
    }
}

nonisolated extension Call where Answer == [Title] {
    static func search(profile: Int, q: String? = nil, kind: Kind? = nil, genre: String? = nil, platform: Int? = nil, sort: Sort? = nil, event: Bool? = nil, home: String? = nil, limit: Int? = nil, offset: Int? = nil) -> Self {
        Self("GET", "/api/search", query: [("profile", profile), ("q", q), ("kind", kind?.rawValue), ("genre", genre), ("platform", platform), ("sort", sort?.rawValue), ("event", event), ("home", home), ("limit", limit), ("offset", offset)])
    }
}

nonisolated extension Call where Answer == [Showing] {
    static func searchProgrammes(profile: Int, q: String) -> Self {
        Self("GET", "/api/search/programmes", query: [("profile", profile), ("q", q)])
    }
}

nonisolated extension Call where Answer == [Title] {
    static func similar(profile: Int, id: String) -> Self {
        Self("GET", "/api/similar", query: [("profile", profile), ("id", id)])
    }
}

nonisolated extension Call where Answer == [Source] {
    static func sources() -> Self {
        Self("GET", "/api/sources")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func addSource(_ body: NewSource) -> Self {
        Self("POST", "/api/sources", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func changeSource(id: Int, _ body: NewSource) -> Self {
        Self("PUT", "/api/sources/\(segment(id))", body: body)
    }
}

nonisolated extension Call where Answer == Nothing {
    static func removeSource(id: Int) -> Self {
        Self("DELETE", "/api/sources/\(segment(id))")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func refreshSource(id: Int) -> Self {
        Self("POST", "/api/sources/\(segment(id))/refresh")
    }
}

nonisolated extension Call where Answer == Nothing {
    static func stop(id: String) -> Self {
        Self("POST", "/api/stop/\(segment(id))")
    }
}

nonisolated extension Call where Answer == Page {
    static func title(profile: Int, id: String) -> Self {
        Self("GET", "/api/title", query: [("profile", profile), ("id", id)])
    }
}

nonisolated extension Call where Answer == Nothing {
    static func trust(_ body: Password) -> Self {
        Self("POST", "/api/trust", body: body)
    }
}

nonisolated struct Account: Codable, Hashable, Sendable {
    var id: Int
    var kind: AccountKind
    /// Whether it may add sources of its own.
    var mayAddSources: Bool
    /// Also typed to sign in.
    var name: String

    enum CodingKeys: String, CodingKey {
        case id
        case kind
        case mayAddSources = "may_add_sources"
        case name
    }
}

/// An account, for the administrator. The names of its people stay in it.
nonisolated struct AccountCard: Decodable, Hashable, Sendable {
    var id: Int
    var kind: AccountKind
    /// Whether it may add sources of its own.
    var mayAddSources: Bool
    /// Also typed to sign in.
    var name: String
    var devices: Int
    var profiles: Int
    /// See `Rights`.
    var screens: Int?
    /// How many sources it added.
    var sources: Int

    enum CodingKeys: String, CodingKey {
        case id
        case kind
        case mayAddSources = "may_add_sources"
        case name
        case devices
        case profiles
        case screens
        case sources
    }
}

nonisolated enum AccountKind: String, Codable, CaseIterable, Sendable {
    case admin
    case personal
    case shared
}

nonisolated struct Channel: Decodable, Hashable, Sendable {
    var favourite: Bool
    var next: Programme?
    var now: Programme?
    /// How many days back its programmes can be watched.
    var replayDays: Int
    var title: Title
    /// What it is about: "sport", "news"...
    var topic: String?

    enum CodingKeys: String, CodingKey {
        case favourite
        case next
        case now
        case replayDays = "replay_days"
        case title
        case topic
    }
}

/// For a device that wants to come in without a password.
nonisolated struct Code: Decodable, Hashable, Sendable {
    /// To type on a device that is already in.
    var code: String
    /// To ask whether that happened. Not to be shown.
    var secret: String
}

/// What a film or series is about.
nonisolated struct Details: Decodable, Hashable, Sendable {
    /// From what age, in the country of the server's language.
    var age: Int?
    /// A wide picture.
    var backdrop: String?
    var cast: [String] = []
    var director: String?
    /// As written by the source, in any language.
    var genres: [String] = []
    var minutes: Int?
    var plot: String?

    enum CodingKeys: String, CodingKey {
        case age
        case backdrop
        case cast
        case director
        case genres
        case minutes
        case plot
    }
}

nonisolated extension Details {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        age = try all.decodeIfPresent(Int.self, forKey: .age)
        backdrop = try all.decodeIfPresent(String.self, forKey: .backdrop)
        cast = try all.decodeIfPresent([String].self, forKey: .cast) ?? []
        director = try all.decodeIfPresent(String.self, forKey: .director)
        genres = try all.decodeIfPresent([String].self, forKey: .genres) ?? []
        minutes = try all.decodeIfPresent(Int.self, forKey: .minutes)
        plot = try all.decodeIfPresent(String.self, forKey: .plot)
    }
}

/// A signed-in device.
nonisolated struct Device: Decodable, Hashable, Sendable {
    /// Unix seconds.
    var added: Int
    /// The one asking.
    var here: Bool
    var id: Int
    var name: String
    var seen: Int
}

nonisolated enum DoorState: String, Codable, CaseIterable, Sendable {
    case new
    case closed
    case open
}

nonisolated struct DoorView: Decodable, Hashable, Sendable {
    var account: Account?
    var state: DoorState
}

/// Why a person may want to look at a match.
nonisolated enum Doubt: String, Codable, CaseIterable, Sendable {
    case wrongId = "wrong-id"
    case otherTitle = "other-title"
    case otherLength = "other-length"
}

/// A film or an episode that a device keeps, or will. Its files are
/// `film.mp4`, `playing.json` (a `Playing`), both at `/api/downloads/<id>/`.
/// They can be asked for at once: the answer comes when they are there.
nonisolated struct Download: Decodable, Hashable, Sendable {
    var id: String
    var number: Int
    var quality: Quality
    /// 0 for a film.
    var season: Int
    /// How much of it the server has got from the source, from 0 to 1.
    var share: Double
    /// Of its file in bytes, once it is known.
    var size: Int?
    var state: DownloadState
    var title: String
    var version: Int
    var watched: Watch?
}

nonisolated enum DownloadState: String, Codable, CaseIterable, Sendable {
    case waiting
    case fetching
    case preparing
    case ready
    case received
    case full
    case unavailable
}

nonisolated struct EpisodeCard: Codable, Hashable, Sendable {
    var image: String?
    var minutes: Int?
    var name: String?
    var number: Int
    var plot: String?
    var season: Int
}

/// The episodes of a series.
nonisolated struct Episodes: Decodable, Hashable, Sendable {
    /// See `Page::complete`.
    var complete: Bool
    var episodes: [EpisodeCard]
}

/// Where a fact comes from, weakest first.
nonisolated enum Evidence: String, Codable, CaseIterable, Sendable {
    case label
    case declared
}

/// A title worth a large picture.
nonisolated struct Featured: Decodable, Hashable, Sendable {
    var details: Details
    var title: Title
}

nonisolated struct Group: Decodable, Hashable, Sendable {
    var id: String
    var titles: Int
}

/// The most precise word last.
nonisolated enum Hdr: String, Codable, CaseIterable, Sendable {
    case hdr10
    case hdr10Plus = "hdr10-plus"
    case dolbyVision = "dolby-vision"
}

nonisolated struct Home: Decodable, Hashable, Sendable {
    var favourites: [Title]
    var featured: [Featured]
    var live: [Channel]
    var resume: [Resume]
    var rows: [Row]
}

nonisolated enum Kind: String, Codable, CaseIterable, Sendable {
    case movie
    case series
    case live
}

/// Never contains the token.
nonisolated struct MetadataState: Decodable, Hashable, Sendable {
    /// The service did not answer, or not accept the token any more.
    var failing: Bool
    /// Nothing if there is no token.
    var language: String?
    /// Titles still to be asked about.
    var left: Int
}

nonisolated struct NewAccount: Codable, Hashable, Sendable {
    var name: String
    var password: String
    /// For several people, each with their profile.
    var shared: Bool
}

nonisolated struct NewDownload: Codable, Hashable, Sendable {
    /// Those of the season.
    var numbers: [Int] = []
    /// The random name that the device also plays under.
    var player: String
    var profile: Int
    /// For episodes.
    var season: Int?
    var title: String
    /// The one to keep. An episode it does not have comes from one like it.
    var version: Int

    enum CodingKeys: String, CodingKey {
        case numbers
        case player
        case profile
        case season
        case title
        case version
    }
}

nonisolated extension NewDownload {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        numbers = try all.decodeIfPresent([Int].self, forKey: .numbers) ?? []
        player = try all.decode(String.self, forKey: .player)
        profile = try all.decode(Int.self, forKey: .profile)
        season = try all.decodeIfPresent(Int.self, forKey: .season)
        title = try all.decode(String.self, forKey: .title)
        version = try all.decode(Int.self, forKey: .version)
    }
}

nonisolated struct NewMetadata: Codable, Hashable, Sendable {
    /// Language of titles and descriptions, such as "fr".
    var language: String
    /// The personal key or token from the service's site. Never shown again.
    /// Without it, the one given before is kept.
    var token: String?
}

nonisolated struct NewProfile: Codable, Hashable, Sendable {
    /// Only sees what is for children.
    var child: Bool = false
    /// Index in the apps' palette.
    var colour: Int
    /// Language of the interface and of the sound, such as "fr".
    var language: String
    /// Country whose channels come first.
    var market: String
    var name: String
    /// Prefers the original sound with subtitles.
    var original: Bool = false

    enum CodingKeys: String, CodingKey {
        case child
        case colour
        case language
        case market
        case name
        case original
    }
}

nonisolated extension NewProfile {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        child = try all.decodeIfPresent(Bool.self, forKey: .child) ?? false
        colour = try all.decode(Int.self, forKey: .colour)
        language = try all.decode(String.self, forKey: .language)
        market = try all.decode(String.self, forKey: .market)
        name = try all.decode(String.self, forKey: .name)
        original = try all.decodeIfPresent(Bool.self, forKey: .original) ?? false
    }
}

nonisolated struct NewSource: Codable, Hashable, Sendable {
    /// The accounts that may use it; everyone if there is none. Only the
    /// administrator chooses: what others add is for their account.
    var accounts: [Int]?
    /// Country of names that do not say.
    var market: String?
    var name: String
    var password: String?
    /// Streams the subscription allows at the same time.
    var streams: Int
    /// The login. To change something else, all three can be left out.
    var url: String?
    var username: String?
}

/// What a device has, told to learn what it may keep.
nonisolated struct OnDevice: Codable, Hashable, Sendable {
    var player: String
    var profile: Int
    /// Those whose files arrived: the server does not need its own any more.
    var received: [String] = []

    enum CodingKeys: String, CodingKey {
        case player
        case profile
        case received
    }
}

nonisolated extension OnDevice {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        player = try all.decode(String.self, forKey: .player)
        profile = try all.decode(Int.self, forKey: .profile)
        received = try all.decodeIfPresent([String].self, forKey: .received) ?? []
    }
}

nonisolated struct Page: Decodable, Hashable, Sendable {
    /// Whether the sources said everything they know. Otherwise, ask again soon.
    var complete: Bool
    /// Here the genres are ours, not the source's words.
    var details: Details
    var favourite: Bool
    /// Where it can be seen in this person's country, besides here.
    var platforms: [Platform]
    var title: Title
    var versions: [Version]
    /// For a film, at most one.
    var watched: [Watch]
}

nonisolated struct Password: Codable, Hashable, Sendable {
    var password: String
}

nonisolated struct Pin: Codable, Hashable, Sendable {
    var pin: String
}

nonisolated struct Platform: Decodable, Hashable, Sendable {
    var id: Int
    /// A square picture.
    var logo: String?
    var name: String
}

nonisolated struct PlatformOrder: Codable, Hashable, Sendable {
    /// Numbers of platforms. Those left out come after.
    var order: [Int]
    var profile: Int
}

nonisolated struct Playing: Decodable, Hashable, Sendable {
    /// Where the player finds the HLS playlist.
    var address: String
    /// Exactly where the playlist starts, counted like `Request::at`: a little
    /// before what was asked, where the picture can start. Nothing for a channel
    /// that is watched live.
    var at: Double?
    var audio: [Track]
    var audioPlaying: Int?
    /// How many seconds late a channel is received live, if that is known. What
    /// was `now - delay` is on.
    var delay: Double?
    /// Unknown for a channel.
    var duration: Int?
    /// Where to start watching, in seconds from there. There may be no picture
    /// before.
    var from: Double
    /// To stop it.
    var id: String
    /// What the person can choose, best first. "sd" also stands for unknown.
    var qualities: [Quality]
    var quality: Quality
    /// Each at `subtitles-<index>.vtt`, next to the playlist. Their times count
    /// from the beginning of the film, not of the playlist. `main.m3u8`, there
    /// too, is for players that show them by themselves: each has its number for
    /// a name.
    var subtitles: [Track]
    var subtitlesIn: Quality?
    var subtitlesSuggested: Int?
    var version: Int
    /// This version and those a person would not tell from it: the same language
    /// and quality. Another one can be right when this one shows something else.
    var versions: [Int]

    enum CodingKeys: String, CodingKey {
        case address
        case at
        case audio
        case audioPlaying = "audio_playing"
        case delay
        case duration
        case from
        case id
        case qualities
        case quality
        case subtitles
        case subtitlesIn = "subtitles_in"
        case subtitlesSuggested = "subtitles_suggested"
        case version
        case versions
    }
}

nonisolated struct Profile: Codable, Hashable, Sendable {
    /// Only sees what is for children.
    var child: Bool = false
    /// Index in the apps' palette.
    var colour: Int
    /// Language of the interface and of the sound, such as "fr".
    var language: String
    /// Country whose channels come first.
    var market: String
    var name: String
    /// Prefers the original sound with subtitles.
    var original: Bool = false
    var id: Int
    /// The PIN must be given on this device.
    var locked: Bool
    /// Others cannot enter it.
    var pin: Bool

    enum CodingKeys: String, CodingKey {
        case child
        case colour
        case language
        case market
        case name
        case original
        case id
        case locked
        case pin
    }
}

nonisolated extension Profile {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        child = try all.decodeIfPresent(Bool.self, forKey: .child) ?? false
        colour = try all.decode(Int.self, forKey: .colour)
        language = try all.decode(String.self, forKey: .language)
        market = try all.decode(String.self, forKey: .market)
        name = try all.decode(String.self, forKey: .name)
        original = try all.decodeIfPresent(Bool.self, forKey: .original) ?? false
        id = try all.decode(Int.self, forKey: .id)
        locked = try all.decode(Bool.self, forKey: .locked)
        pin = try all.decode(Bool.self, forKey: .pin)
    }
}

/// One line of a TV guide. Times are Unix seconds.
nonisolated struct Programme: Decodable, Hashable, Sendable {
    var description: String?
    /// The guide's identifier of the channel.
    var guide: String
    var start: Int
    var stop: Int
    var subtitle: String?
    var title: String
}

nonisolated struct Progress: Codable, Hashable, Sendable {
    var duration: Int
    var number: Int
    /// Seconds since the beginning.
    var position: Int
    var season: Int
    var profile: Int
    /// When, in Unix seconds, for what was watched without the server. Now by
    /// default.
    var seen: Int?
    var title: String
    var version: Int
}

/// What a sound or subtitle track is for.
nonisolated enum Purpose: String, Codable, CaseIterable, Sendable {
    case everything
    case forced
    case hearing
    case described
    case commentary
}

nonisolated enum Quality: String, Codable, CaseIterable, Sendable {
    case sd
    case hd
    case fhd
    case uhd
}

/// Why nothing plays, in terms a person can act on.
nonisolated enum Refusal: Decodable, Hashable, Sendable {
    /// Every stream the sources allow is in use, or every screen the account has.
    /// `watching` are the people of the same account who use some: nothing is
    /// said of the others, so there can be none.
    case busy(watching: [String])
    /// The sources did not deliver.
    case unreachable
    /// The device cannot show any version.
    case unsupported
    /// The title comes from a file, not from a subscription.
    case notPlayable
    /// No source kept that moment of the channel.
    case noReplay
    /// The same player asked for something else meanwhile.
    case replaced

    enum CodingKeys: String, CodingKey {
        case reason, watching
    }

    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        switch try all.decode(String.self, forKey: .reason) {
        case "busy": self = try .busy(watching: all.decode([String].self, forKey: .watching))
        case "unreachable": self = .unreachable
        case "unsupported": self = .unsupported
        case "not-playable": self = .notPlayable
        case "no-replay": self = .noReplay
        case "replaced": self = .replaced
        case let word:
            throw DecodingError.dataCorruptedError(forKey: .reason, in: all, debugDescription: word)
        }
    }
}

nonisolated struct Request: Codable, Hashable, Sendable {
    /// Where to start. For a film or an episode: seconds from the beginning,
    /// which is the default. For a channel: a past moment in Unix seconds, or
    /// what is on now.
    var at: Int?
    /// An audio track of `Playing::audio`.
    var audio: Int?
    /// Versions that just failed in this player, or that the person does not want:
    /// they show something else than they should. Similar ones are tried before.
    var avoid: [Int] = []
    /// Going back on a channel: the moment that was being watched. The answer is
    /// before it, also when the source kept nothing just before.
    var before: Double?
    /// What the device can show: "h264", "hevc", "av1"...
    var codecs: [String]
    /// If `at` was counted back from what a channel shows live: the delay that
    /// was believed, `Playing::delay` or zero.
    var delay: Double?
    var number: Int?
    /// A random name the player keeps while it is open. One player plays one
    /// thing: a new request ends the previous one, even if it is still starting.
    var player: String
    var profile: Int
    var quality: Quality?
    var screen: Quality?
    /// For an episode.
    var season: Int?
    /// A language of the sound chosen by the person, for a version whose tracks
    /// are not known yet.
    var sound: String?
    var title: String
    /// Chosen by the person; otherwise the best one is.
    var version: Int?

    enum CodingKeys: String, CodingKey {
        case at
        case audio
        case avoid
        case before
        case codecs
        case delay
        case number
        case player
        case profile
        case quality
        case screen
        case season
        case sound
        case title
        case version
    }
}

nonisolated extension Request {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        at = try all.decodeIfPresent(Int.self, forKey: .at)
        audio = try all.decodeIfPresent(Int.self, forKey: .audio)
        avoid = try all.decodeIfPresent([Int].self, forKey: .avoid) ?? []
        before = try all.decodeIfPresent(Double.self, forKey: .before)
        codecs = try all.decode([String].self, forKey: .codecs)
        delay = try all.decodeIfPresent(Double.self, forKey: .delay)
        number = try all.decodeIfPresent(Int.self, forKey: .number)
        player = try all.decode(String.self, forKey: .player)
        profile = try all.decode(Int.self, forKey: .profile)
        quality = try all.decodeIfPresent(Quality.self, forKey: .quality)
        screen = try all.decodeIfPresent(Quality.self, forKey: .screen)
        season = try all.decodeIfPresent(Int.self, forKey: .season)
        sound = try all.decodeIfPresent(String.self, forKey: .sound)
        title = try all.decode(String.self, forKey: .title)
        version = try all.decodeIfPresent(Int.self, forKey: .version)
    }
}

/// Something to continue. `position` is 0 for the next episode of a series.
nonisolated struct Resume: Decodable, Hashable, Sendable {
    var title: Title
    var watch: Watch
}

/// What the administrator allows an account.
nonisolated struct Rights: Codable, Hashable, Sendable {
    /// Its own sources. Those it has already stay.
    var mayAddSources: Bool
    /// How many screens it may use at once with the sources of the
    /// administrator; as many as they allow if there is none.
    var screens: Int?

    enum CodingKeys: String, CodingKey {
        case mayAddSources = "may_add_sources"
        case screens
    }
}

nonisolated struct Row: Decodable, Hashable, Sendable {
    var kind: Kind?
    var theme: Theme
    var titles: [Title]
}

nonisolated struct Schedule: Decodable, Hashable, Sendable {
    var programmes: [Programme]
    /// How many days back they can be watched.
    var replayDays: Int

    enum CodingKeys: String, CodingKey {
        case programmes
        case replayDays = "replay_days"
    }
}

/// A programme found by its name, and the channel that shows it.
nonisolated struct Showing: Decodable, Hashable, Sendable {
    var channel: Title
    var programme: Programme
    /// How many days back this channel can be watched.
    var replayDays: Int

    enum CodingKeys: String, CodingKey {
        case channel
        case programme
        case replayDays = "replay_days"
    }
}

nonisolated struct SignIn: Codable, Hashable, Sendable {
    var name: String
    var password: String
}

nonisolated enum Sort: String, Codable, CaseIterable, Sendable {
    case name
    case recent
    case popular
}

/// Never contains the login.
nonisolated struct Source: Decodable, Hashable, Sendable {
    /// The accounts that may use it; everyone if there is none.
    var accounts: [Int]?
    var error: String?
    var id: Int
    var market: String?
    var name: String
    /// Imported from a file, it can be browsed but not played.
    var playable: Bool
    /// Unix seconds.
    var refreshed: Int?
    var refreshing: Bool
    var streams: Int
}

/// What the titles of a row have in common.
nonisolated enum Theme: Decodable, Hashable, Sendable {
    /// Chosen for this person.
    case forYou
    /// Like something they watched.
    case because(name: String)
    /// What people look at this week.
    case popular
    case new
    case genre(genre: String)

    enum CodingKeys: String, CodingKey {
        case id, name, genre
    }

    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        switch try all.decode(String.self, forKey: .id) {
        case "for-you": self = .forYou
        case "because": self = try .because(name: all.decode(String.self, forKey: .name))
        case "popular": self = .popular
        case "new": self = .new
        case "genre": self = try .genre(genre: all.decode(String.self, forKey: .genre))
        case let word:
            throw DecodingError.dataCorruptedError(forKey: .id, in: all, debugDescription: word)
        }
    }
}

/// A film, series or channel, as a card shows it.
nonisolated struct Title: Codable, Hashable, Sendable {
    var event: Bool
    var guide: String?
    var id: String
    var image: String?
    var kind: Kind
    var market: String?
    var name: String
    var versions: Int
    /// A wide picture.
    var wide: String?
    var year: Int?
}

nonisolated struct Track: Decodable, Hashable, Sendable {
    /// Its number in the file.
    var index: Int
    /// Two letters if known, such as "fr".
    var language: String?
    /// The market it is made for, if the file says: Canadian French is "ca".
    var market: String?
    /// As written in the file, often technical.
    var name: String?
    var purpose: Purpose
}

nonisolated struct TypedCode: Codable, Hashable, Sendable {
    /// The account to sign the device in to: that of the person by default. Only
    /// the administrator can choose another.
    var account: Int?
    var code: String
}

/// One way to watch a title.
nonisolated struct Version: Decodable, Hashable, Sendable {
    var audioChannels: Int?
    var audioCodec: String?
    var catchupDays: Int
    var category: String?
    var doubt: Doubt?
    var hdr: Hdr?
    var id: Int
    var kbps: Int?
    /// Those of the sound, once it was played.
    var languages: [String] = []
    var market: String?
    var multiAudio: Bool
    var name: String
    /// From a source that this account added.
    var personal: Bool = false
    var quality: Quality?
    var qualityFrom: Evidence?
    var source: String
    var subtitled: Bool
    /// Those of the subtitles that say everything, once the file was opened.
    var subtitles: [String]?
    var videoCodec: String?
    /// About how many kilobits a second of it takes: `kbps` if that is likely,
    /// otherwise what is usual for such a picture.
    var weight: Int

    enum CodingKeys: String, CodingKey {
        case audioChannels = "audio_channels"
        case audioCodec = "audio_codec"
        case catchupDays = "catchup_days"
        case category
        case doubt
        case hdr
        case id
        case kbps
        case languages
        case market
        case multiAudio = "multi_audio"
        case name
        case personal
        case quality
        case qualityFrom = "quality_from"
        case source
        case subtitled
        case subtitles
        case videoCodec = "video_codec"
        case weight
    }
}

nonisolated extension Version {
    init(from decoder: any Decoder) throws {
        let all = try decoder.container(keyedBy: CodingKeys.self)
        audioChannels = try all.decodeIfPresent(Int.self, forKey: .audioChannels)
        audioCodec = try all.decodeIfPresent(String.self, forKey: .audioCodec)
        catchupDays = try all.decode(Int.self, forKey: .catchupDays)
        category = try all.decodeIfPresent(String.self, forKey: .category)
        doubt = try all.decodeIfPresent(Doubt.self, forKey: .doubt)
        hdr = try all.decodeIfPresent(Hdr.self, forKey: .hdr)
        id = try all.decode(Int.self, forKey: .id)
        kbps = try all.decodeIfPresent(Int.self, forKey: .kbps)
        languages = try all.decodeIfPresent([String].self, forKey: .languages) ?? []
        market = try all.decodeIfPresent(String.self, forKey: .market)
        multiAudio = try all.decode(Bool.self, forKey: .multiAudio)
        name = try all.decode(String.self, forKey: .name)
        personal = try all.decodeIfPresent(Bool.self, forKey: .personal) ?? false
        quality = try all.decodeIfPresent(Quality.self, forKey: .quality)
        qualityFrom = try all.decodeIfPresent(Evidence.self, forKey: .qualityFrom)
        source = try all.decode(String.self, forKey: .source)
        subtitled = try all.decode(Bool.self, forKey: .subtitled)
        subtitles = try all.decodeIfPresent([String].self, forKey: .subtitles)
        videoCodec = try all.decodeIfPresent(String.self, forKey: .videoCodec)
        weight = try all.decode(Int.self, forKey: .weight)
    }
}

/// How far a profile got. Films are season 0, number 0.
nonisolated struct Watch: Codable, Hashable, Sendable {
    var duration: Int
    var number: Int
    /// Seconds since the beginning.
    var position: Int
    var season: Int
}
