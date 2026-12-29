import Testing

@testable import Canapp

struct VersionsTests {
    private func version(
        _ id: Int, _ quality: Quality?, market: String, sound: Int? = nil, hdr: Hdr? = nil, doubt: Doubt? = nil
    ) -> Version {
        Version(
            audioChannels: sound, catchupDays: 0, doubt: doubt, hdr: hdr, id: id, market: market, multiAudio: false,
            name: "", quality: quality, source: "", subtitled: false,
            weight: 5000)
    }

    @Test func `shows the best there is in the language of the person`() {
        let versions = [version(1, .uhd, market: "us", sound: 8), version(2, .fhd, market: "fr", sound: 6)]
        #expect(marks(of: versions, home: "fr", Words("en")) == ["Full HD", "5.1"])
        #expect(marks(of: versions, home: "de", Words("en")) == ["4K", "7.1"], "of the others if there is none")
    }

    @Test func `offers a language, then its qualities, the best of each first`() {
        let versions = [
            version(1, .uhd, market: "us"), version(2, .fhd, market: "fr"), version(3, .hd, market: "fr"),
            version(4, .fhd, market: "fr"), version(5, .uhd, market: "fr", doubt: .otherTitle),
        ]
        let offer = Offer(versions, home: "fr", Words("en"))
        #expect(offer.languages == ["French", "English"])
        #expect(offer.qualities(in: "French") == [.fhd, .hd])
        #expect(offer.versions(in: "French").map(\.id) == [2, 3, 4])
        #expect(offer.language(of: 1) == "English")
    }

    @Test func `promises nothing that is not known`() {
        #expect(marks(of: [version(1, nil, market: "fr")], home: "fr", Words("en")).isEmpty)
    }
}
