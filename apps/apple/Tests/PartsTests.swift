import Testing

@testable import Canapp

struct PartsTests {
    /// As the server writes it.
    private func list(_ numbers: ClosedRange<Int>, ended: Bool = false) -> PartList {
        var text = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:4\n#EXT-X-MAP:URI=\"init.mp4\"\n"
        for n in numbers { text += "#EXTINF:\(n % 2 == 0 ? "4.000" : "2.500"),\npart-\(n).m4s\n" }
        return PartList(text + (ended ? "#EXT-X-ENDLIST\n" : ""))!
    }

    @Test func `reads the parts and their lengths`() {
        let read = list(0...1, ended: true)
        #expect(read.parts == [.init(number: 0, length: 4), .init(number: 1, length: 2.5)])
        #expect(read.ended)
        #expect(!list(0...1).ended)
    }

    @Test func `another answer is not a list`() {
        #expect(PartList("<html>") == nil)
        #expect(PartList("") == nil)
    }

    @Test func `a channel loses its beginning and gains at its end`() {
        var received = Received()
        received.read(list(0...3))
        #expect(received.range == 0...13)
        received.read(list(2...5))
        #expect(received.range == 6.5...19.5)
        #expect(received.longest == 4)
        #expect(received.count == 4)
    }

    @Test func `a list that is shorter for a moment moves nothing`() {
        var received = Received()
        received.read(list(0...5))
        let before = received
        received.read(list(0...3))
        #expect(received == before)
    }

    @Test func `the same list twice changes nothing`() {
        var received = Received()
        received.read(list(0...3))
        let before = received
        received.read(list(0...3))
        #expect(received == before)
    }
}
