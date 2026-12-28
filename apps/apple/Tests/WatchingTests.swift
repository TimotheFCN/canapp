import Testing

@testable import Canapp

struct WatchingTests {
    private let extra = EpisodeCard(number: 1, season: 0)
    private let first = EpisodeCard(number: 1, season: 1)
    private let second = EpisodeCard(number: 2, season: 1)
    private let third = EpisodeCard(number: 1, season: 2)
    private var all: [EpisodeCard] { [extra, first, second, third] }

    private func seen(_ episode: EpisodeCard, _ position: Int) -> Watch {
        Watch(duration: 1000, number: episode.number, position: position, season: episode.season)
    }

    private func expect(
        _ watched: [Watch], _ episode: EpisodeCard, at: Int, _ location: SourceLocation = #_sourceLocation
    ) {
        let next = upNext(all, watched: watched)
        #expect(next?.episode == episode && next?.at == at, sourceLocation: location)
    }

    @Test func `a series starts with its first episode, not with its extras`() {
        expect([], first, at: 0)
        #expect(upNext([], watched: []) == nil)
    }

    @Test func `an episode is taken up where it was left`() {
        expect([seen(first, 1000), seen(second, 400)], second, at: 400)
    }

    @Test func `after an episode comes the next one, also of another season`() {
        expect([seen(second, 950)], third, at: 0)
    }

    @Test func `after its end a series starts again`() {
        expect([seen(third, 1000)], first, at: 0)
    }

    @Test func `the credits do not count as something left to watch`() {
        #expect(seen(first, 940).finished)
        #expect(!seen(first, 900).finished)
        #expect(!Watch(duration: 0, number: 1, position: 0, season: 1).finished)
    }

    @Test func `extras come after the seasons`() {
        #expect(seasons(of: all) == [1, 2, 0])
    }

    @Test func `a programme can be seen again as long as its channel keeps its beginning`() {
        let day = 86_400
        let programme = Programme(guide: "one", start: 10 * day, stop: 10 * day + 3600, title: "News")
        #expect(programme.kept(days: 2, Double(11 * day)))
        #expect(!programme.kept(days: 2, Double(12 * day)))
        #expect(!programme.kept(days: 2, Double(9 * day)))
        #expect(programme.when(Double(10 * day)) == .on)
        #expect(programme.when(Double(10 * day + 3600)) == .over)
        #expect(programme.when(Double(10 * day - 1)) == .coming)
    }
}
