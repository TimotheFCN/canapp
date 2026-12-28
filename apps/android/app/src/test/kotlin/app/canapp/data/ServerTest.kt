package app.canapp.data

import app.canapp.api.Refused
import kotlinx.coroutines.runBlocking
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okhttp3.Headers.Companion.headersOf
import okhttp3.HttpUrl
import okhttp3.OkHttpClient
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Before
import org.junit.Test

class ServerTest {
    private val house = MockWebServer()
    private val http = OkHttpClient()

    @Before fun open() = house.start()

    @After fun close() = house.close()

    private fun meant(typed: String) = Server.candidates(typed).map { it.toString() }

    @Test
    fun `an address at home is first tried as Canapp answers there`() {
        val home = listOf("http://192.168.1.20:8100/", "http://192.168.1.20/", "https://192.168.1.20/")
        assertEquals(home, meant(" 192.168.1.20/ "))
        assertEquals("http://nas:8100/", meant("nas").first())
        assertEquals("http://nas.local:8100/", meant("nas.local").first())
        assertEquals(listOf("http://nas:9000/", "https://nas:9000/"), meant("nas:9000"))
    }

    @Test
    fun `a name of the internet is first tried with a certificate`() {
        assertEquals("https://tv.example.org/", meant("tv.example.org").first())
    }

    @Test
    fun `a complete address is taken as it is`() {
        assertEquals(listOf("http://tv.example.org/"), meant("http://tv.example.org"))
        assertEquals(emptyList<String>(), meant("http://"))
    }

    @Test
    fun `something that is not Canapp is not taken for it`() = runBlocking {
        val connect = { address: HttpUrl -> Server(address, http, "test") }
        house.enqueue(MockResponse(body = "<html>My router</html>"))
        assertNull(Server.find("127.0.0.1:${house.port}", connect))
        house.enqueue(MockResponse(body = """{"state":"open","later":1}"""))
        val found = Server.find("127.0.0.1:${house.port}", connect)
        assertEquals(house.port, found?.address?.port)
    }

    @Test
    fun `a refusal says why and until when`() {
        val server = Server(house.url("/"), http, "test")
        val told = mutableListOf<Int>()
        server.onRefused = told::add
        house.enqueue(MockResponse(429, headersOf("retry-after", "30"), "wait"))
        val refused = assertThrows(Refused::class.java) { runBlocking { server.door() } }
        assertEquals(listOf(429, "wait", 30), listOf(refused.status, refused.body, refused.retryAfter))
        assertEquals(listOf(429), told)
    }

    @Test
    fun `names go to the server as they are written`() = runBlocking {
        val server = Server(house.url("/"), http, "test")
        house.enqueue(MockResponse(body = """{"complete":true,"episodes":[]}"""))
        server.episodes(1, "series:Été & co")
        val url = house.takeRequest().url
        assertEquals("series:Été & co", url.queryParameter("id"))
    }
}
