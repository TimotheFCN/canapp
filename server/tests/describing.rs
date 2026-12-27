//! Learning about titles from a pretend metadata service.

use canapp::catalogue::{Catalogue, Shared};
use canapp::entry::Kind;
use canapp::rules::Rules;
use canapp::sources::NewSource;
use canapp::store::{Search, Store, Title};
use canapp::web::{App, router};
use fake_provider::metadata::{self, Asked, TOKEN};
use fake_provider::{PASSWORD, Provider, USERNAME, first, start};
use serde_json::{Value, json};
use std::time::Duration;

mod home;
use home::{SECRET, add_person, enter, person};

struct House {
    address: String,
    http: reqwest::Client,
    asked: Asked,
    store: Shared,
}

async fn house() -> House {
    let mut provider = Provider { ..first() };
    provider.movies.extend([
        // No ID, an ID that does not exist, an adult film in an ordinary category.
        ("FR | Le Cabinet du docteur Caligari (1920)", 1, None),
        ("FR | Le Cabinet du docteur Caligari (1920) (VOST)", 1, Some(404)),
        ("FR | Une nuit au salon (1921)", 1, Some(963)),
        // Nobody knows this one.
        ("FR | Vacances chez nous (1925)", 1, None),
    ]);
    let store = Store::temporary(Rules::default()).unwrap();
    let source = NewSource {
        name: "first".into(),
        url: start(provider).await,
        username: USERNAME.into(),
        password: PASSWORD.into(),
        market: None,
        streams: 1,
    };
    store.save_source(&source).unwrap();
    let store = Catalogue::new(store).unwrap();
    let asked = Asked::default();
    let app = App::new(store.clone(), &metadata::start(asked.clone()).await).await.unwrap();
    app.refresher().refresh("first").await;
    tokio::spawn(app.metadata().keep_learning());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router(app, None)).await });
    let http = enter(&address, "Ana", SECRET).await;
    add_person(&address, &http, person("Ana")).await;
    House { address, http, asked, store }
}

impl House {
    async fn connect(&self, token: &str, language: &str) -> u16 {
        let body = json!({"token": token, "language": language});
        let answer = self.http.put(format!("{}/api/metadata", self.address)).json(&body).send().await;
        answer.unwrap().status().as_u16()
    }

    async fn get(&self, path: &str) -> Value {
        self.http.get(format!("{}{path}", self.address)).send().await.unwrap().json().await.unwrap()
    }

    fn films(&self) -> Vec<Title> {
        let store = self.store.read();
        store.search(Search { kind: Some(Kind::Movie), limit: 50, ..Default::default() }).unwrap()
    }

    /// Waits until the catalogue looks like this.
    async fn until(&self, what: &str, there: impl Fn(&[Title]) -> bool) -> Vec<Title> {
        for _ in 0..200 {
            let films = self.films();
            if there(&films) {
                return films;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{what}: {:#?}", self.films());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn titles_are_described_merged_and_filtered() {
    let house = house().await;
    assert_eq!(house.connect("a.wrong.token", "fr").await, 422);
    assert_eq!(house.get("/api/metadata").await["language"], Value::Null);
    assert!(house.films().iter().any(|f| f.name == "Une nuit au salon"));

    assert_eq!(house.connect(TOKEN, "fr").await, 204);
    let films = house.until("the search is over", |films| films.iter().any(|f| f.id == "movie:tmdb:962")).await;
    // Caligari is one film, though one entry has no ID and the other a wrong one.
    assert_eq!(
        films.iter().map(|f| (f.name.as_str(), f.versions, f.image.is_some())).collect::<Vec<_>>(),
        [
            ("Le Cabinet du docteur Caligari", 2, true),
            ("Le Voyage dans la Lune", 2, true),
            ("Metropolis", 3, true),
            ("Nosferatu le vampire", 2, true),
            ("Vacances chez nous", 1, false),
        ]
    );
    let found = house.get("/api/search?q=trip%20to%20the%20moon").await;
    assert_eq!(found[0]["name"], "Le Voyage dans la Lune");
    let page = house.get("/api/title?profile=1&id=movie:tmdb:775").await;
    assert_eq!(page["details"]["plot"], "L'histoire de « Le Voyage dans la Lune ».");
    assert_eq!((&page["details"]["director"], &page["details"]["minutes"]), (&json!("Une Réalisatrice"), &json!(15)));
    assert_eq!(page["details"]["genres"], json!(["scifi"]));

    // The state says that it works, and never the token.
    let state = house.get("/api/metadata").await;
    assert_eq!(state, json!({"language": "fr", "left": 0, "failing": false}));

    // Another language replaces everything. The token is kept.
    assert_eq!(house.connect("", "de").await, 204);
    house.until("titles in German", |films| films.iter().any(|f| f.name.contains("Symphonie des Grauens"))).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_someone_opens_is_asked_once() {
    let house = house().await;
    let page = house.get("/api/title?profile=1&id=series:tmdb:29146").await;
    assert_eq!(page["title"]["image"], Value::Null);
    house.connect(TOKEN, "fr").await;
    let page = house.get("/api/title?profile=1&id=series:tmdb:29146").await;
    assert_eq!(page["title"]["image"], "https://image.tmdb.org/t/p/w500/poster-29146.jpg");

    let episodes = "/api/episodes?profile=1&id=series:tmdb:29146";
    house.get(episodes).await;
    let seen = house.get(episodes).await;
    let seen: Vec<_> = seen.as_array().unwrap().iter().map(|e| (e["name"].as_str(), e["image"].is_string())).collect();
    // The second season is numbered in another way, so it is left alone.
    assert_eq!(seen, [(Some("Titre 1.1"), true), (Some("Titre 1.2"), true), (Some("Partie 1"), false)]);
    let paths = house.asked.paths();
    assert!(paths.iter().filter(|p| *p == "tv/29146").count() <= 3, "{paths:?}");
}
