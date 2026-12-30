//! Learning about titles from a pretend metadata service.

use canapp::api::{App, router};
use canapp::catalogue::entry::Kind;
use canapp::catalogue::rules::Rules;
use canapp::catalogue::{Catalogue, Shared};
use canapp::sources::NewSource;
use canapp::store::{Search, Store, Title};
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
    slow_house(Duration::ZERO).await
}

/// The same, with a source that takes its time.
async fn slow_house(slowness: Duration) -> House {
    let mut provider = Provider { slowness, ..first() };
    provider.movies.extend([
        // No ID, an ID that does not exist, an adult film in an ordinary category.
        ("FR | Le Cabinet du docteur Caligari (1920)", 1, None),
        ("FR | Le Cabinet du docteur Caligari (1920) (VOST)", 1, Some(404)),
        ("FR | Une nuit au salon (1921)", 1, Some(963)),
        // Nobody knows this one.
        ("FR | Vacances chez nous (1925)", 1, None),
    ]);
    provider.live.push(("FR | CHAÎNE JEUNESSE HD", "", 0));
    provider.movies.push(("FR | Le Mécano de la « General » (1926)", 1, Some(961)));
    let mut store = Store::temporary(Rules::default()).unwrap();
    let source = NewSource {
        name: "first".into(),
        url: start(provider).await,
        username: USERNAME.into(),
        password: PASSWORD.into(),
        market: None,
        streams: 1,
        accounts: None,
    };
    store.save_source(None, None, &source).unwrap();
    let store = Catalogue::new(store).unwrap();
    let asked = Asked::default();
    let app = App::new(store.clone(), &metadata::start(asked.clone()).await).await.unwrap();
    app.refresher().refresh(1).await;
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

    /// The same, once the sources said everything.
    async fn whole(&self, path: &str) -> Value {
        for _ in 0..200 {
            let answer = self.get(path).await;
            if answer["complete"] == true {
                return answer;
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        panic!("{path} never ends");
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
            ("Le Mécano de la « General »", 1, true),
            ("Le Voyage dans la Lune", 2, true),
            ("Metropolis", 3, true),
            ("Nosferatu le vampire", 2, true),
            ("Vacances chez nous", 1, false),
        ]
    );
    let found = house.get("/api/search?profile=1&q=trip%20to%20the%20moon").await;
    assert_eq!(found[0]["name"], "Le Voyage dans la Lune");
    let page = house.get("/api/title?profile=1&id=movie:tmdb:775").await;
    assert_eq!(page["details"]["plot"], "L'histoire de « Le Voyage dans la Lune ».");
    assert_eq!((&page["details"]["director"], &page["details"]["minutes"]), (&json!("Une Réalisatrice"), &json!(15)));
    assert_eq!(page["details"]["genres"], json!(["scifi"]));
    // For everyone in France, whatever other countries say.
    assert_eq!(page["details"]["age"], 0);
    assert_eq!(house.get("/api/title?profile=1&id=movie:tmdb:653").await["details"]["age"], 12);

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
    let seen = house.whole(episodes).await;
    let seen: Vec<_> =
        seen["episodes"].as_array().unwrap().iter().map(|e| (e["name"].as_str(), e["image"].is_string())).collect();
    // The second season is numbered in another way, so it is left alone.
    assert_eq!(seen, [(Some("Titre 1.1"), true), (Some("Titre 1.2"), true), (Some("Partie 1"), false)]);
    let paths = house.asked.paths();
    assert!(paths.iter().filter(|p| *p == "tv/29146").count() <= 3, "{paths:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_child_only_sees_what_is_for_children() {
    let house = house().await;
    let child = |on: bool| json!({"name": "Ana", "colour": 0, "language": "fr", "market": "fr", "child": on});
    let is_child = async |on: bool| {
        let sent = house.http.put(format!("{}/api/profiles/1", house.address)).json(&child(on)).send().await.unwrap();
        assert_eq!(sent.status(), 200);
    };
    let names = async |path: &str| -> Vec<String> {
        let found = house.get(path).await;
        found
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.get("title").unwrap_or(t)["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let films = "/api/search?profile=1&kind=movie";
    let channels = "/api/channels?profile=1&market=fr";
    assert!(names(channels).await.len() > 1);

    // Nobody knows yet which films are for children. What a source calls a
    // channel for children often is not one.
    is_child(true).await;
    assert_eq!(names(films).await, [""; 0]);
    assert_eq!(names(channels).await, [""; 0]);

    // The others are not for families, or not for children in some country, or
    // have no rating.
    house.connect(TOKEN, "fr").await;
    house.until("the search is over", |films| films.iter().any(|f| f.id == "movie:tmdb:962")).await;
    assert_eq!(names(films).await, ["Metropolis"]);
    let status = async |id: &str| {
        let page = house.http.get(format!("{}/api/title?profile=1&id={id}", house.address)).send().await.unwrap();
        page.status().as_u16()
    };
    assert_eq!((status("movie:tmdb:19").await, status("movie:tmdb:653").await), (200, 404));
    let play = json!({"profile": 1, "title": "movie:tmdb:653", "player": "1", "codecs": ["avc1"]});
    let refused = house.http.post(format!("{}/api/play", house.address)).json(&play).send().await.unwrap();
    assert_eq!(refused.status(), 409);

    is_child(false).await;
    assert_eq!((names(films).await.len(), status("movie:tmdb:653").await), (6, 200));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_does_not_wait_for_the_source() {
    let house = slow_house(Duration::from_millis(1500)).await;
    house.connect(TOKEN, "fr").await;
    let episodes = "/api/episodes?profile=1&id=series:tmdb:29146";
    let began = std::time::Instant::now();
    let first = house.get(episodes).await;
    assert!(began.elapsed() < Duration::from_millis(1400), "{:?}", began.elapsed());
    // What there should be, without what was not shown yet.
    let numbers = |answer: &Value| -> Vec<(u64, u64)> {
        let episodes = answer["episodes"].as_array().unwrap().iter();
        episodes.map(|e| (e["season"].as_u64().unwrap(), e["number"].as_u64().unwrap())).collect()
    };
    assert_eq!((numbers(&first), &first["complete"]), (vec![(1, 1), (1, 2), (1, 3), (2, 5)], &json!(false)));
    // Then what the source really has.
    assert_eq!(numbers(&house.whole(episodes).await), [(1, 1), (1, 2), (2, 1)]);

    let film = "/api/title?profile=1&id=movie:tmdb:775";
    let began = std::time::Instant::now();
    assert_eq!(house.get(film).await["complete"], false);
    assert!(began.elapsed() < Duration::from_secs(1));
    // Both versions are asked about at the same time.
    let page = house.whole(film).await;
    assert!(began.elapsed() < Duration::from_millis(2800), "{:?}", began.elapsed());
    let told: Vec<_> = page["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| json!([v["quality"], v["quality_from"], v["hdr"], v["video_codec"], v["audio_channels"], v["kbps"]]))
        .collect();
    assert_eq!(told[0], json!(["hd", "declared", "hdr10", "h264", 6, 4200]));
    // Its category says it more precisely.
    assert_eq!(told[1][2], "dolby-vision");
}

#[tokio::test(flavor = "multi_thread")]
async fn titles_are_suggested_and_found_by_platform() {
    let house = house().await;
    house.connect(TOKEN, "fr").await;
    house.until("the search is over", |films| films.iter().any(|f| f.id == "movie:tmdb:962")).await;
    let ids = |titles: &Value| -> Vec<String> {
        titles.as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_owned()).collect()
    };
    let row = async |theme: &str| -> Vec<String> {
        let home = house.get("/api/home?profile=1").await;
        let row = home["rows"].as_array().unwrap().iter().find(|r| r["theme"]["id"] == theme).cloned();
        row.map_or(Vec::new(), |r| ids(&r["titles"]))
    };
    assert_eq!(row("popular").await, ["movie:tmdb:653", "movie:tmdb:775"]);
    // What is popular comes first, then the others.
    let popular = house.get("/api/search?profile=1&kind=movie&sort=popular").await;
    assert_eq!(ids(&popular)[..2], ["movie:tmdb:653", "movie:tmdb:775"]);
    assert_eq!(ids(&popular).len(), 6);

    // A shop is not a platform, two ways to pay are one, and nothing is not shown.
    let platforms = house.get("/api/platforms?profile=1").await;
    let logo = "https://image.tmdb.org/t/p/w500/1.jpg";
    assert_eq!(platforms[0], json!({"id": 1, "name": "Muet+", "logo": logo}));
    let numbers = |platforms: &Value| -> Vec<u64> {
        platforms.as_array().unwrap().iter().map(|p| p["id"].as_u64().unwrap()).collect()
    };
    assert_eq!(numbers(&platforms), [1, 5]);
    assert_eq!(house.get("/api/platforms?profile=1&kind=series").await, json!([]));
    let offered = house.get("/api/search?profile=1&kind=movie&platform=1&sort=popular").await;
    assert_eq!(ids(&offered), ["movie:tmdb:19", "movie:tmdb:653"]);
    let page = house.get("/api/title?profile=1&id=movie:tmdb:19").await;
    assert_eq!(page["platforms"][0]["name"], "Muet+");

    // Each person puts them in their own order.
    let order = |order: Value| {
        let body = json!({"profile": 1, "order": order});
        house.http.put(format!("{}/api/platforms", house.address)).json(&body).send()
    };
    for (wanted, seen) in [(json!([5]), [5, 1]), (json!([99, 1, 5]), [1, 5]), (json!([]), [1, 5])] {
        assert_eq!(order(wanted).await.unwrap().status(), 204);
        assert_eq!(numbers(&house.get("/api/platforms?profile=1").await), seen);
        assert_eq!(numbers(&house.get("/api/platforms?profile=1&kind=movie").await), seen);
    }

    // What is like a film comes in the order of the service.
    assert_eq!(
        ids(&house.get("/api/similar?profile=1&id=movie:tmdb:775").await)[..2],
        ["movie:tmdb:961", "movie:tmdb:19"]
    );
}

#[test]
fn what_someone_watched_decides_what_they_are_shown() {
    use canapp::accounts::profiles::{NewProfile, Watch};
    use canapp::catalogue::entry::Entry;
    let mut store = Store::temporary(Rules::default()).unwrap();
    let entries: Vec<Entry> = (1..=30u32)
        .map(|n| {
            let film = json!({"kind": "movie", "remote_id": n.to_string(), "name": format!("Film numéro {n} (1920)"), "tmdb": n, "image": "http://x/"});
            serde_json::from_value(film).unwrap()
        })
        .collect();
    store.import("first", Some("fr"), &entries, false).unwrap();
    let ids = |numbers: std::ops::RangeInclusive<u32>| numbers.map(|n| format!("movie:tmdb:{n}")).collect::<Vec<_>>();
    // Films 1 and 2 are both like 20.
    store.save_list("like movie:tmdb:1", &ids(10..=20)).unwrap();
    store.save_list("like movie:tmdb:2", &ids(20..=29)).unwrap();
    let hash = canapp::accounts::Hashed::nobody();
    let account = store.add_account("Ana", &hash, canapp::accounts::AccountKind::Admin).unwrap().unwrap().id;
    let ana = NewProfile {
        name: "Ana".into(),
        colour: 0,
        language: "fr".into(),
        market: "fr".into(),
        original: false,
        child: false,
    };
    let ana = store.add_profile(account, &ana).unwrap().unwrap().id;
    let suggested = |store: &Store| {
        let rows = store.home(ana).unwrap().rows;
        let find = |theme: &str| {
            let row = rows.iter().find(|r| json!(r.theme)["id"] == theme);
            row.map_or(Vec::new(), |r| r.titles.iter().map(|t| t.id.clone()).collect::<Vec<_>>())
        };
        (find("for-you"), find("because"))
    };
    assert_eq!(suggested(&store), (vec![], vec![]));

    let watch = |position: u32| Watch { season: 0, number: 0, position, duration: 6000 };
    for (film, position) in [(1, 6000), (2, 6000), (12, 6000)] {
        store.save_watch(ana, &format!("movie:tmdb:{film}"), film, watch(position), None).unwrap();
    }
    let (for_you, _) = suggested(&store);
    assert_eq!(for_you[0], "movie:tmdb:20", "both films lead to it");
    assert!(!for_you.contains(&"movie:tmdb:12".to_owned()), "already seen");
}
