package app.canapp.data

import app.canapp.api.Api
import app.canapp.api.Refused
import java.io.IOException
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.testTimeSource
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class CacheTest {
    private object Nobody : Api() {
        override suspend fun <T> exchange(
            method: String,
            path: String,
            query: List<Pair<String, Any?>>,
            body: String?,
            read: (Int, String) -> T,
        ): T = error("the queries of these tests answer themselves")
    }

    private var asked = 0

    private fun counting(key: String = "home 1") = Query(key, fresh = 5.minutes) { ++asked }

    private fun TestScope.cache() = Cache(Nobody, backgroundScope, testTimeSource)

    private fun <T> TestScope.look(cache: Cache, query: Query<T>) = backgroundScope.launch { cache.look(query) }

    @Test
    fun `going back shows what was there without asking again`() = runTest {
        val cache = cache()
        val first = look(cache, counting())
        runCurrent()
        first.cancel()
        advanceTimeBy(1.minutes)
        look(cache, counting())
        assertEquals(1, cache.state(counting()).value.value)
        runCurrent()
        assertEquals(1, asked)
    }

    @Test
    fun `an old answer is shown while a new one comes`() = runTest {
        val cache = cache()
        look(cache, counting()).also { runCurrent() }.cancel()
        advanceTimeBy(6.minutes)
        look(cache, counting())
        assertEquals(1, cache.state(counting()).value.value)
        runCurrent()
        assertEquals(2, cache.state(counting()).value.value)
    }

    @Test
    fun `who looks at what changed gets it again`() = runTest {
        val cache = cache()
        look(cache, counting())
        runCurrent()
        cache.changed("title", "search")
        runCurrent()
        assertEquals(1, asked)
        cache.changed("home")
        runCurrent()
        assertEquals(2, asked)
    }

    @Test
    fun `an answer asked for before a change does not count`() = runTest {
        val cache = cache()
        val slow = CompletableDeferred<Unit>()
        val query =
            Query("home 1") {
                val mine = ++asked
                if (mine == 1) slow.await()
                mine
            }
        look(cache, query)
        runCurrent()
        cache.changed("home")
        slow.complete(Unit)
        runCurrent()
        assertEquals(2, cache.state(query).value.value)
    }

    @Test
    fun `what is not complete is asked again until it is`() = runTest {
        val cache = cache()
        val query = Query("title 1 x", again = { n: Int -> 1.seconds.takeIf { n < 3 } }) { ++asked }
        look(cache, query)
        advanceTimeBy(1.minutes)
        assertEquals(3, cache.state(query).value.value)
        assertEquals(3, asked)
    }

    @Test
    fun `a lost connection is tried once more, a refusal is not`() = runTest {
        val cache = cache()
        val unsteady = Query("home 1") { if (++asked == 1) throw IOException() else asked }
        look(cache, unsteady)
        advanceTimeBy(2.seconds)
        assertEquals(Loaded(2), cache.state(unsteady).value)

        asked = 0
        val refused = Query<Int>("title 1 x") { throw Refused(404).also { asked++ } }
        look(cache, refused)
        advanceTimeBy(2.seconds)
        assertTrue(cache.state(refused).value.failed)
        assertEquals(1, asked)
    }

    @Test
    fun `what was shown stays when the server stops answering`() = runTest {
        val cache = cache()
        val query = Query("home 1") { if (++asked > 1) throw IOException() else "rows" }
        look(cache, query)
        runCurrent()
        cache.changed("home")
        advanceTimeBy(2.seconds)
        val now = cache.state(query).value
        assertEquals("rows", now.value)
        assertTrue(now.error != null && !now.failed)
    }

    @Test
    fun `nothing of one account is shown to the next`() = runTest {
        val cache = cache()
        look(cache, counting()).also { runCurrent() }.cancel()
        cache.doorChanged()
        assertNull(cache.state(counting()).value.value)
    }
}
