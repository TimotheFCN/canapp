package app.canapp.data

import androidx.annotation.StringRes
import app.canapp.R

/** What a genre, or a kind of channels, is called: alone, and as a row of films or series. */
internal class Genre(@StringRes val name: Int, @StringRes val films: Int = name, @StringRes val series: Int = name)

internal val GENRES =
    mapOf(
        "action" to Genre(R.string.genre_action, R.string.films_action, R.string.series_action),
        "adventure" to Genre(R.string.genre_adventure, R.string.films_adventure, R.string.series_adventure),
        "animation" to Genre(R.string.genre_animation, R.string.films_animation, R.string.series_animation),
        "comedy" to Genre(R.string.genre_comedy, R.string.films_comedy, R.string.series_comedy),
        "crime" to Genre(R.string.genre_crime, R.string.films_crime, R.string.series_crime),
        "documentary" to Genre(R.string.genre_documentary, R.string.films_documentary, R.string.series_documentary),
        "drama" to Genre(R.string.genre_drama, R.string.films_drama, R.string.series_drama),
        "family" to Genre(R.string.genre_family, R.string.films_family, R.string.series_family),
        "fantasy" to Genre(R.string.genre_fantasy, R.string.films_fantasy, R.string.series_fantasy),
        "history" to Genre(R.string.genre_history, R.string.films_history, R.string.series_history),
        "horror" to Genre(R.string.genre_horror, R.string.films_horror, R.string.series_horror),
        "music" to Genre(R.string.genre_music, R.string.films_music, R.string.series_music),
        "mystery" to Genre(R.string.genre_mystery, R.string.films_mystery, R.string.series_mystery),
        "reality" to Genre(R.string.genre_reality, R.string.films_reality, R.string.series_reality),
        "romance" to Genre(R.string.genre_romance, R.string.films_romance, R.string.series_romance),
        "scifi" to Genre(R.string.genre_scifi, R.string.films_scifi, R.string.series_scifi),
        "show" to Genre(R.string.genre_show, R.string.films_show, R.string.series_show),
        "sport" to Genre(R.string.genre_sport, R.string.films_sport, R.string.series_sport),
        "thriller" to Genre(R.string.genre_thriller, R.string.films_thriller, R.string.series_thriller),
        "war" to Genre(R.string.genre_war, R.string.films_war, R.string.series_war),
        "western" to Genre(R.string.genre_western, R.string.films_western, R.string.series_western),
        "general" to Genre(R.string.genre_general),
        "news" to Genre(R.string.genre_news),
        "kids" to Genre(R.string.genre_kids),
        "movies" to Genre(R.string.genre_movies),
        "entertainment" to Genre(R.string.genre_entertainment),
        "nonstop" to Genre(R.string.genre_nonstop),
        "other" to Genre(R.string.genre_other),
    )
