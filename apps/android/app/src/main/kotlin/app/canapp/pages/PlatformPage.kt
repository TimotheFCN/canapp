package app.canapp.pages

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.canapp.R
import app.canapp.api.Kind
import app.canapp.api.Platform
import app.canapp.api.Sort
import app.canapp.app.LocalNavigator
import app.canapp.app.LocalSession
import app.canapp.app.Route
import app.canapp.data.LocalWords
import app.canapp.data.Queries
import app.canapp.data.watch
import app.canapp.ui.LitBy
import app.canapp.ui.LocalShape
import app.canapp.ui.PlatformLogo
import app.canapp.ui.ShelfWaiting
import app.canapp.ui.Text
import app.canapp.ui.Type

private class Offer(val name: Int, val kind: Kind, val sort: Sort)

private val OFFERS =
    listOf(
        Offer(R.string.popular_films, Kind.Movie, Sort.Popular),
        Offer(R.string.popular_series, Kind.Series, Sort.Popular),
        Offer(R.string.new_films, Kind.Movie, Sort.Recent),
        Offer(R.string.new_series, Kind.Series, Sort.Recent),
    )

/** What one streaming platform offers, among what can be watched here. */
@Composable
fun PlatformPage(platform: Platform) {
    val t = LocalWords.current
    val shape = LocalShape.current
    val navigator = LocalNavigator.current
    val profile = LocalSession.current.profile.id
    LitBy(platform.logo)
    Sections(top = 36.dp) {
        item("name") {
            Row(Modifier.padding(horizontal = shape.edge), verticalAlignment = Alignment.CenterVertically) {
                PlatformLogo(platform, 56.dp)
                Spacer(Modifier.width(18.dp))
                Text(platform.name, style = Type.page)
            }
        }
        items(OFFERS, key = { it.name }) { offer ->
            val titles = watch(Queries.offered(profile, offer.kind, platform.id, offer.sort))
            if (titles.value == null && !titles.failed) ShelfWaiting()
            else if (!titles.value.isNullOrEmpty())
                Posters(
                    t(offer.name),
                    titles.value,
                    { navigator.open(Route.Browse(offer.kind, platform = platform.id, sort = offer.sort)) },
                )
        }
    }
}
