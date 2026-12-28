import Testing

@testable import Canapp

final class SlownessTests {
    private var slowness = Slowness(now: 0)

    private func received(took: Double, ahead: Double = 3) -> Bool {
        slowness.received(length: 4, took: took, ahead: ahead)
    }
    private func waits(_ seconds: Double) -> Bool { slowness.waits(for: seconds, longest: 2) }
    private func stopped(_ now: Double) -> Bool { slowness.stopped(now: now) }

    @Test func `parts that take longer to come than to watch are too slow, once`() {
        var told: [Bool] = []
        for _ in 0..<8 { told.append(received(took: 5)) }
        #expect(told == [false, false, true, false, false, false, false, false])
    }

    @Test func `one slow part among others is not`() {
        for _ in 0..<5 {
            for _ in 0..<2 { #expect(!received(took: 5)) }
            #expect(!received(took: 1))
        }
    }

    @Test func `nothing is too slow while enough is ready`() {
        for _ in 0..<5 { #expect(!received(took: 5, ahead: 30)) }
    }

    @Test func `a part that does not come at all is too slow`() {
        #expect(!waits(6))
        #expect(waits(7))
    }

    @Test func `a picture that keeps stopping is too slow, unless someone jumped`() {
        for now in [60.0, 62, 64] {
            slowness.jumped(now: now)
            #expect(!stopped(now + 1))
        }
        #expect(!stopped(85))
        #expect(!stopped(105))
        #expect(stopped(125))
    }

    @Test func `stops that are far apart are not`() {
        for i in 1...6 { #expect(!stopped(Double(i) * 70)) }
    }

    @Test func `goes down one step at a time, and not below HD`() {
        let all = Quality.allCases
        #expect(Quality.uhd.below(in: all) == .fhd)
        #expect(Quality.fhd.below(in: all) == .hd)
        #expect(Quality.hd.below(in: all) == nil)
        #expect(Quality.sd.below(in: all) == nil)
        #expect(Quality.uhd.below(in: [.uhd, .hd]) == .hd)
    }

    @Test func `the lowest of several limits counts`() {
        #expect(Quality.lowest(.hd, nil, .uhd) == .hd)
        #expect(Quality.lowest(nil, nil) == nil)
    }
}
