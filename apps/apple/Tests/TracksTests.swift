import Testing

@testable import Canapp

struct TracksTests {
    private func track(
        _ index: Int, _ language: String?, _ market: String? = nil, _ purpose: Purpose = .everything,
        name: String? = nil
    ) -> Track {
        Track(index: index, language: language, market: market, name: name, purpose: purpose)
    }

    private func playing(_ subtitles: [Track], suggested: Int?) -> Playing {
        Playing(
            address: "/a", audio: [], from: 0, id: "1", qualities: [.hd], quality: .hd, subtitles: subtitles,
            subtitlesSuggested: suggested, version: 1, versions: [1])
    }

    @Test func `reads what was chosen in the version before`() {
        let now = playing(
            [track(4, "en"), track(5, "fr", "ca"), track(6, "fr", "fr"), track(7, "fr", nil, .hearing)], suggested: 4)
        #expect(now.subtitles(for: .suggested) == 4)
        #expect(now.subtitles(for: .off) == nil)
        #expect(now.subtitles(for: .like(track(1, "fr", "fr"))) == 6)
        #expect(now.subtitles(for: .like(track(1, "fr", "ch"))) == 5, "of another country rather than nothing")
        #expect(now.subtitles(for: .like(track(1, "de"))) == nil)
    }

    @Test func `names a track by its language and what sets it apart`() {
        let named = named(
            [
                track(1, "en"), track(2, "fr", "ca"), track(3, "fr", "fr"), track(4, "fr", "fr", .hearing),
                track(5, nil, name: "Track A"), track(6, nil), track(7, "en"),
            ], Words("fr"))
        #expect(named.map(\.id) == [2, 3, 4, 1, 7, 5, 6], "the person's language first")
        #expect(
            named.map(\.text) == ["Français", "Français", "Français", "Anglais", "Anglais 2", "Track A", "Piste 7"])
        #expect(named[0].more == "Canada")
        #expect(named[1].more == "France")
        #expect(named[2].more?.hasPrefix("France, ") == true)
        #expect(named[3].more == nil)
    }
}
