import SwiftUI

/// Texts, names and times in the language of the person who watches, which may not be that of the device.
nonisolated struct Words: Equatable, Sendable {
    static let languages = ["en", "fr"]

    let language: String
    let locale: Locale

    init(_ language: String) {
        self.language = Self.languages.contains(language) ? language : "en"
        // Alone, "en" is American: 08:45 PM.
        locale = Locale(identifier: self.language == "en" ? "en_GB" : self.language)
    }

    /// For who is not known yet.
    static var ofDevice: Words { Words(Locale.current.language.languageCode?.identifier ?? "en") }

    func callAsFunction(_ text: LocalizedStringResource) -> String {
        var text = text
        text.locale = locale
        return String(localized: text)
    }

    /// A length: "45 min", "1 h 05".
    func minutes(_ m: Int) -> String {
        m < 60 ? "\(m) min" : "\(m / 60) h \((m % 60).formatted(.number.precision(.integerLength(2))))"
    }

    func season(_ n: Int) -> String { n == 0 ? self(.extras) : self(.season(n)) }

    func episodeShort(_ place: EpisodeCard.Place) -> String {
        place.season == 0 ? self(.extraShort(place.number)) : self(.episodeShort(place.season, place.number))
    }

    /// "Season 1, episode 3".
    func place(_ place: EpisodeCard.Place) -> String {
        "\(season(place.season)), \(self(.episode(place.number)).lowercased(with: locale))"
    }

    func age(_ a: Int) -> String { a == 0 ? self(.allAges) : self(.age(a)) }

    func genre(_ id: String) -> String { named("genre_\(id)") ?? id.capitalized(with: locale) }

    /// Of a row: "Action films".
    func genreRow(_ id: String, _ kind: Kind) -> String {
        named("\(kind == .series ? "series" : "films")_\(id)") ?? genre(id)
    }

    /// A text whose name comes from the server, if there is one.
    private func named(_ key: String) -> String? {
        let text = self(LocalizedStringResource(String.LocalizationValue(key)))
        return text == key ? nil : text
    }

    func purpose(_ p: Purpose) -> String? {
        switch p {
        case .everything: nil
        case .forced: self(.forced)
        case .hearing: self(.hearing)
        case .described: self(.described)
        case .commentary: self(.commentary)
        }
    }

    func quality(_ q: Quality) -> String {
        switch q {
        case .uhd: "4K"
        case .fhd: "Full HD"
        case .hd: "HD"
        case .sd: "Standard"
        }
    }

    func spoken(_ code: String) -> String { capital(locale.localizedString(forLanguageCode: code) ?? code) }

    /// A country, or an area that is not one or not under its official code.
    func market(_ id: String) -> String {
        switch id {
        case "uk": region("GB")
        case "en", "ar": spoken(id)
        case "latam": region("419")
        case "af": self(.africa)
        case "other": self(.elsewhere)
        case "exyu": "Ex-Yu"
        default: region(id)
        }
    }

    private func region(_ code: String) -> String {
        locale.localizedString(forRegionCode: code) ?? code.uppercased()
    }

    /// The language of the films made for a market, or its name if there are several.
    func tongue(_ id: String) -> String { Self.mixed.contains(id) ? market(id) : spoken(Self.tongues[id] ?? id) }

    /// What is spoken in films for a market, where that is not its own code.
    private static let tongues = [
        "us": "en", "uk": "en", "latam": "es", "br": "pt", "at": "de", "jp": "ja", "kr": "ko", "cn": "zh", "al": "sq",
        "cz": "cs", "dk": "da", "ee": "et", "gr": "el", "il": "he", "rs": "sr", "se": "sv", "si": "sl", "ua": "uk",
        "ir": "fa", "pk": "ur", "vn": "vi",
    ]
    /// Where several are, or whose code means something else as a language.
    private static let mixed: Set = ["be", "ch", "ca", "af", "exyu", "in"]

    func time(_ seconds: Int) -> String { clock(Date(timeIntervalSince1970: Double(seconds)), exact: false) }

    private func clock(_ date: Date, exact: Bool) -> String {
        let parts = Calendar.current.dateComponents([.hour, .minute, .second], from: date)
        let two = { (n: Int?) in (n ?? 0).formatted(.number.precision(.integerLength(2)).grouping(.never)) }
        return ([parts.hour, parts.minute] + (exact ? [parts.second] : [])).map(two).joined(separator: ":")
    }

    /// "Yesterday", "Thu 24".
    func day(_ date: Date) -> String {
        let calendar = Calendar.current
        let days = calendar.dateComponents(
            [.day], from: calendar.startOfDay(for: .now), to: calendar.startOfDay(for: date)
        ).day!
        if abs(days) > 1 { return capital(date.formatted(.dateTime.weekday().day().locale(locale))) }
        let named = RelativeDateTimeFormatter()
        named.dateTimeStyle = .named
        named.locale = locale
        return capital(named.localizedString(from: DateComponents(day: days)))
    }

    /// To the second, and with its day unless it is today: "Yesterday 20:45:12".
    func moment(_ seconds: Double) -> String {
        let date = Date(timeIntervalSince1970: seconds)
        let time = clock(date, exact: true)
        return Calendar.current.isDateInToday(date) ? time : "\(day(date)) \(time)"
    }

    /// Of a file: "3.21 GB".
    func size(_ bytes: Int) -> String { size(bytes, digits: 3) }

    /// Of one that nobody has seen yet: "≈ 3.2 GB".
    func about(_ bytes: Int) -> String { "≈ " + size(bytes, digits: 2) }

    private func size(_ bytes: Int, digits: Double) -> String {
        let step = pow(10, max(floor(log10(Double(max(bytes, 1)))) + 1 - digits, 0))
        let round = Int64((Double(bytes) / step).rounded() * step)
        return round.formatted(.byteCount(style: .file, spellsOutZero: false).locale(locale))
    }

    /// "9.9 Mbit/s".
    func rate(_ kbps: Int) -> String {
        (Double(kbps) / 1000).formatted(.number.precision(.fractionLength(1)).locale(locale)) + " Mbit/s"
    }

    func capital(_ text: String) -> String { text.prefix(1).uppercased(with: locale) + text.dropFirst() }
}

nonisolated extension Words {
    /// A time in a film: "4:05", "1:04:05".
    static func position(_ seconds: Double) -> String {
        let s = Int(max(seconds, 0))
        let (h, m) = (s / 3600, s / 60 % 60)
        let two = { (n: Int) in n < 10 ? "0\(n)" : "\(n)" }
        return h > 0 ? "\(h):\(two(m)):\(two(s % 60))" : "\(m):\(two(s % 60))"
    }

    /// When the evening starts. Until 5 in the morning, it is still the last one.
    static func evening(_ now: Double) -> Int {
        let day = Date(timeIntervalSince1970: now - 5 * 3600)
        return Int(Calendar.current.date(bySettingHour: 20, minute: 45, second: 0, of: day)!.timeIntervalSince1970)
    }
}

extension EnvironmentValues {
    @Entry var words = Words.ofDevice
}
