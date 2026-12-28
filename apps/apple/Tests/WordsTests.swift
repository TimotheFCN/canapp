import Foundation
import Testing

@testable import Canapp

struct WordsTests {
    private let en = Words("en")
    private let fr = Words("fr")

    @Test func `speaks the language of the person, not of the device`() {
        #expect(en.season(2) == "Season 2")
        #expect(fr.season(2) == "Saison 2")
        #expect(fr.spoken("en") == "Anglais")
        #expect(Words("xx") == en)
    }

    /// Their names come from the server, so nothing else says that one is missing.
    @Test(arguments: ["en", "fr"]) func `every text exists in every language`(_ language: String) throws {
        let folder = try #require(Bundle.main.path(forResource: language, ofType: "lproj"))
        let other = try #require(Bundle.main.path(forResource: language == "en" ? "fr" : "en", ofType: "lproj"))
        let keys = { (folder: String) in
            try Set(
                ["strings", "stringsdict"].flatMap { type in
                    let file = URL(filePath: folder).appending(path: "Localizable.\(type)")
                    guard let data = try? Data(contentsOf: file) else { return [String]() }
                    let all = try PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any]
                    return Array((all ?? [:]).keys)
                })
        }
        let mine = try keys(folder)
        #expect(!mine.isEmpty)
        #expect(try keys(other).subtracting(mine).isEmpty)
    }

    @Test func `writes lengths and positions`() {
        #expect(en.minutes(45) == "45 min")
        #expect(en.minutes(65) == "1 h 05")
        #expect(Words.position(245) == "4:05")
        #expect(Words.position(3845) == "1:04:05")
        #expect(Words.position(-3) == "0:00")
    }

    @Test func `the evening lasts until five in the morning`() throws {
        let calendar = Calendar.current
        let evening = try #require(
            calendar.date(from: DateComponents(year: 2026, month: 3, day: 10, hour: 20, minute: 45)))
        let hours = { (n: Double) in Words.evening(evening.timeIntervalSince1970 + n * 3600) }
        #expect(hours(-10) == Int(evening.timeIntervalSince1970))
        #expect(hours(6) == Int(evening.timeIntervalSince1970))
        #expect(hours(10) == Int(evening.timeIntervalSince1970) + 86_400)
    }
}
