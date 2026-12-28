import Foundation
import Testing

@testable import Canapp

struct ServerTests {
    private func candidates(_ typed: String) -> [String] { Server.candidates(typed).map(\.absoluteString) }

    @Test func `an address at home is first tried as Canapp answers there`() {
        #expect(
            candidates("192.168.1.20") == ["http://192.168.1.20:8100", "http://192.168.1.20", "https://192.168.1.20"])
        #expect(candidates(" nas:9000/ ") == ["http://nas:9000", "https://nas:9000"])
        #expect(candidates("nas.local").first == "http://nas.local:8100")
    }

    @Test func `a name of the internet is first tried with a certificate`() {
        #expect(candidates("tv.example.org").first == "https://tv.example.org")
    }

    @Test func `a complete address is taken as it is`() {
        #expect(candidates("https://tv.example.org/") == ["https://tv.example.org"])
        #expect(candidates("").isEmpty)
    }

    @Test func `names go to the server as they are written`() {
        let call = Call<Nothing>("GET", "/api/x", query: [("q", "tom & léa+1"), ("page", nil), ("n", 2)])
        #expect(call.address == "/api/x?q=tom%20%26%20l%C3%A9a%2B1&n=2")
        #expect(segment("film/a?b") == "film%2Fa%3Fb")
    }
}
