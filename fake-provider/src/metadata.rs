//! A pretend metadata service, with the few titles the pretend sources have.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const TOKEN: &str = "pretend.metadata.token";

/// What was asked, to check that nothing is asked twice.
#[derive(Clone, Default)]
pub struct Asked(Arc<Mutex<Vec<String>>>);

impl Asked {
    pub fn paths(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

struct Title {
    kind: &'static str,
    id: u32,
    name: &'static str,
    original: &'static str,
    english: &'static str,
    year: u16,
    minutes: u16,
    adult: bool,
    /// In the service's numbers.
    genre: u32,
    /// In France and in the United States.
    ratings: [&'static str; 2],
}

impl Title {
    fn rated(&self) -> Vec<Value> {
        let rated = ["FR", "US"].into_iter().zip(self.ratings);
        rated
            .map(|(country, rating)| match self.kind {
                "movie" => {
                    json!({"iso_3166_1": country, "release_dates": [{"certification": ""}, {"certification": rating}]})
                }
                _ => json!({"iso_3166_1": country, "rating": rating}),
            })
            .collect()
    }
}

static TITLES: [Title; 7] = [
    Title {
        kind: "movie",
        id: 775,
        name: "Le Voyage dans la Lune",
        original: "Le Voyage dans la Lune",
        english: "A Trip to the Moon",
        year: 1902,
        minutes: 15,
        adult: false,
        genre: 878,
        ratings: ["TP", "G"],
    },
    Title {
        kind: "movie",
        id: 19,
        name: "Metropolis",
        original: "Metropolis",
        english: "",
        year: 1927,
        minutes: 2,
        adult: false,
        genre: 10751,
        ratings: ["TP", "PG"],
    },
    Title {
        kind: "movie",
        id: 653,
        name: "Nosferatu le vampire",
        original: "Nosferatu, eine Symphonie des Grauens",
        english: "Nosferatu",
        year: 1922,
        minutes: 95,
        adult: false,
        genre: 27,
        ratings: ["12", ""],
    },
    Title {
        kind: "movie",
        id: 961,
        name: "Le Mécano de la « General »",
        original: "The General",
        english: "",
        year: 1926,
        minutes: 79,
        adult: false,
        genre: 10751,
        ratings: ["TP", "R"],
    },
    // Only found by searching: no source gives this ID.
    Title {
        kind: "movie",
        id: 962,
        name: "Le Cabinet du docteur Caligari",
        original: "Das Cabinet des Dr. Caligari",
        english: "The Cabinet of Dr. Caligari",
        year: 1920,
        minutes: 77,
        adult: false,
        genre: 27,
        ratings: ["", ""],
    },
    Title {
        kind: "movie",
        id: 963,
        name: "Une nuit au salon",
        original: "Une nuit au salon",
        english: "",
        year: 1921,
        minutes: 8,
        adult: true,
        genre: 16,
        ratings: ["TP", "G"],
    },
    Title {
        kind: "tv",
        id: 29146,
        name: "Les Vampires",
        original: "Les Vampires",
        english: "",
        year: 1915,
        minutes: 40,
        adult: false,
        genre: 80,
        ratings: ["10", "TV-14"],
    },
];

fn titles(kind: &str) -> impl Iterator<Item = &'static Title> {
    TITLES.iter().filter(move |t| t.kind == kind)
}

fn describe(t: &Title, language: &str) -> Value {
    let french = language == "fr";
    let name = if french { t.name } else { t.original };
    let (field, original, date) = match t.kind {
        "movie" => ("title", "original_title", "release_date"),
        _ => ("name", "original_name", "first_air_date"),
    };
    let ratings = if t.kind == "movie" { "release_dates" } else { "content_ratings" };
    json!({
        "id": t.id, field: name, original: t.original, date: format!("{}-01-06", t.year), "original_language": "xx",
        "overview": if french { format!("L'histoire de « {} ».", t.name) } else { String::new() },
        "runtime": t.minutes, "genres": [{"id": t.genre, "name": "?"}], "adult": t.adult, "vote_count": 100,
        "poster_path": format!("/poster-{}.jpg", t.id), "backdrop_path": null,
        "credits": {"cast": [{"name": "Une Actrice"}], "crew": [{"name": "Une Réalisatrice", "job": "Director"}]},
        "alternative_titles": {"titles": []},
        "translations": {"translations": [
            {"iso_639_1": "en", "data": {field: t.english, "overview": "What happens."}},
            {"iso_639_1": "fr", "data": {field: t.name, "overview": "?"}},
        ]},
        ratings: {"results": t.rated()},
    })
}

type Shared = State<Asked>;

fn allowed(headers: &HeaderMap) -> bool {
    headers.get(header::AUTHORIZATION).is_some_and(|a| a.as_bytes() == format!("Bearer {TOKEN}").as_bytes())
}

async fn ask(
    State(asked): Shared,
    Path(path): Path<String>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if !allowed(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let first = {
        let mut paths = asked.0.lock().unwrap();
        paths.push(path.clone());
        paths.len() == 1
    };
    if path == "authentication" {
        return Json(json!({"success": true})).into_response();
    }
    // Everyone is asked to slow down once.
    if first || path == "movie/19" && asked.paths().iter().filter(|p| *p == "movie/19").count() == 1 {
        return (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "1")]).into_response();
    }
    let field = |name: &str| q.get(name).map(String::as_str).unwrap_or("");
    if let Some(kind) = path.strip_prefix("search/") {
        let words = field("query").to_lowercase();
        let found = titles(kind).filter(|t| {
            [t.name, t.original, t.english].iter().any(|n| n.to_lowercase().contains(&words))
                && [field("year"), field("first_air_date_year")].contains(&t.year.to_string().as_str())
        });
        return Json(json!({"results": found.map(|t| describe(t, field("language"))).collect::<Vec<_>>()}))
            .into_response();
    }
    let (kind, id) = path.split_once('/').unwrap_or_default();
    let Some(title) = titles(kind).find(|t| t.id.to_string() == id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut answer = describe(title, field("language"));
    // Three episodes in the first season, one in the second.
    for (season, episodes) in [(1, 1..=3), (2, 5..=5)] {
        let name = format!("season/{season}");
        if field("append_to_response").split(',').any(|a| a == name) {
            let episodes = episodes.map(|n: u32| {
                json!({"episode_number": n, "name": format!("Titre {season}.{n}"), "overview": "", "runtime": 40,
                       "still_path": format!("/still-{season}-{n}.jpg")})
            });
            answer[name] = json!({"episodes": episodes.collect::<Vec<_>>()});
        }
    }
    Json(answer).into_response()
}

pub fn router(asked: Asked) -> Router {
    Router::new().route("/3/{*path}", get(ask)).with_state(asked)
}

/// Serves it on a free local port and returns its address.
pub async fn start(asked: Asked) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free local port");
    let address = listener.local_addr().expect("a bound address");
    tokio::spawn(async move { axum::serve(listener, router(asked)).await });
    format!("http://{address}/3")
}
