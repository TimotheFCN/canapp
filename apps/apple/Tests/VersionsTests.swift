import Testing

@testable import Canapp

struct VersionsTests {
    private func version(
        _ id: Int, _ quality: Quality?, market: String, sound: Int? = nil, hdr: Hdr? = nil, doubt: Doubt? = nil
    ) -> Version {
        Version(
            audioChannels: sound, catchupDays: 0, doubt: doubt, hdr: hdr, id: id, market: market, multiAudio: false,
            name: "", quality: quality, source: "", subtitled: false)
    }

    @Test func `shows the best there is in the language of the person`() {
        let versions = [version(1, .uhd, market: "us", sound: 8), version(2, .fhd, market: "fr", sound: 6)]
        #expect(marks(of: versions, home: "fr", Words("en")) == ["Full HD", "5.1"])
        #expect(marks(of: versions, home: "de", Words("en")) == ["4K", "7.1"], "of the others if there is none")
    }

    @Test func `promises nothing that is not known`() {
        #expect(marks(of: [version(1, nil, market: "fr")], home: "fr", Words("en")).isEmpty)
    }
}
