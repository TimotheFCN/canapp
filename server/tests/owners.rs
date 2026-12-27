//! A source for one account: nobody else sees or uses it.

use canapp::api::{App, router};
use canapp::catalogue::Catalogue;
use canapp::catalogue::rules::Rules;
use canapp::store::Store;
use fake_provider::{Connections, PASSWORD, Provider, USERNAME, film, start};
use reqwest::Client;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

mod home;
use home::{SECRET, add_account, add_person, enter, person};

static FILM: LazyLock<(tempfile::TempDir, PathBuf)> = LazyLock::new(|| {
    let folder = tempfile::tempdir().unwrap();
    let film = film(folder.path());
    (folder, film)
});

const FILMS: [(&str, u32, Option<u32>); 2] =
    [("FR | Metropolis (1927)", 1, None), ("FR | Le Voyage dans la Lune (1902)", 1, None)];

struct House {
    address: String,
    admin: Client,
    /// Has a source of its own, or not.
    bo: Client,
    bo_account: i64,
    parents: Client,
    /// Of the source for everyone, and of Bo's.
    connections: [Connections; 2],
}

/// Three accounts; the second source is only for Bo's.
async fn house(with_own: bool) -> House {
    let store = Catalogue::new(Store::temporary(Rules::default()).unwrap()).unwrap();
    let app = App::new(store, "http://127.0.0.1:1").await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router(app, None)).await });
    let admin = enter(&address, "Ana", SECRET).await;
    add_person(&address, &admin, person("Ana")).await;
    let bo_account = add_account(&address, &admin, "Bo", false).await;
    let bo = enter(&address, "Bo", SECRET).await;
    add_person(&address, &bo, person("Bo")).await;
    add_account(&address, &admin, "Parents", true).await;
    let parents = enter(&address, "Parents", SECRET).await;
    add_person(&address, &parents, person("Cy")).await;

    let connections = [Connections::allowing(1), Connections::allowing(1)];
    let base = |c: &Connections| Provider {
        film: Some(FILM.1.clone()),
        connections: c.clone(),
        movie_categories: vec![(1, "|FR| SCIENCE-FICTION")],
        ..Default::default()
    };
    let everyone =
        Provider { movies: FILMS.to_vec(), live: vec![("FR | CHAÎNE UNE HD", "une.fr", 0)], ..base(&connections[0]) };
    let own = Provider {
        movies: vec![FILMS[0], ("FR | Faust (1926)", 1, None)],
        series: vec![("FR | Les Vampires (1915)", None)],
        live: vec![("FR | CHAÎNE UNE HD", "une.fr", 7), ("DE | CHAÎNE SECRÈTE HD", "secret.fr", 7)],
        ..base(&connections[1])
    };
    let mut sources = vec![("Everyone", start(everyone).await, None)];
    if with_own {
        sources.push(("Own", start(own).await, Some(bo_account)));
    }
    for (name, url, account) in sources {
        let source = json!({"name": name, "url": url, "username": USERNAME, "password": PASSWORD, "streams": 1, "account": account});
        let added = admin.post(format!("{address}/api/sources")).json(&source).send().await.unwrap();
        assert_eq!(added.status(), 202);
    }
    let house = House { address, admin, bo, bo_account, parents, connections };
    for _ in 0..200 {
        let sources = house.get(&house.admin, "sources").await;
        let sources = sources.as_array().unwrap();
        if sources.iter().all(|s| s["refreshed"].is_i64() && s["refreshing"] == false) {
            return house;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the sources were not read")
}

/// Every title an answer mentions.
fn titles(answer: &Value, found: &mut BTreeSet<String>) {
    match answer {
        Value::Object(o) => {
            found.extend(o.get("id").and_then(Value::as_str).filter(|id| id.contains(':')).map(str::to_owned));
            o.values().for_each(|v| titles(v, found));
        }
        Value::Array(a) => a.iter().for_each(|v| titles(v, found)),
        _ => {}
    }
}

impl House {
    async fn get(&self, who: &Client, path: &str) -> Value {
        let answer = who.get(format!("{}/api/{path}", self.address)).send().await.unwrap();
        answer.json().await.unwrap_or_default()
    }

    async fn profile(&self, who: &Client) -> i64 {
        self.get(who, "profiles").await[0]["id"].as_i64().unwrap()
    }

    /// How many films someone finds.
    async fn films(&self, who: &Client) -> usize {
        let search = format!("search?profile={}&kind=movie", self.profile(who).await);
        self.get(who, &search).await.as_array().unwrap().len()
    }

    /// What each screen mentions to someone.
    async fn seen(&self, who: &Client) -> Vec<(String, BTreeSet<String>, Value)> {
        let me = self.profile(who).await;
        let mut paths: Vec<String> = [
            "home?profile={me}",
            "search?profile={me}&kind=movie",
            "search?profile={me}&kind=series",
            "search?profile={me}&kind=live",
            "search?profile={me}&q=chaine",
            "search?profile={me}&q=faust",
            "search/programmes?profile={me}&q=emission",
            "channels?profile={me}&market=fr",
            "channels?profile={me}&market=de",
            "evening?profile={me}&market=de&from=0",
            "markets",
            "genres?profile={me}&kind=movie",
            "genres?profile={me}&kind=live",
        ]
        .iter()
        .map(|p| p.replace("{me}", &me.to_string()))
        .collect();
        for id in
            ["movie:name:faust:1926", "movie:name:metropolis:1927", "live:de:chaine secrete", "live:fr:chaine une"]
        {
            for page in ["title", "schedule", "episodes"] {
                paths.push(format!("{page}?profile={me}&id={id}"));
            }
        }
        let mut seen = Vec::new();
        for path in paths {
            let answer = self.get(who, &path).await;
            let mut found = BTreeSet::new();
            titles(&answer, &mut found);
            seen.push((path, found, answer));
        }
        seen
    }

    async fn play(&self, who: &Client, title: &str) -> (u16, Value) {
        let ask = json!({"profile": self.profile(who).await, "title": title, "codecs": ["h264"], "player": "one"});
        let answer = who.post(format!("{}/api/play", self.address)).json(&ask).send().await.unwrap();
        (answer.status().as_u16(), answer.json().await.unwrap())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_sees_a_personal_source() {
    let (with, without) = tokio::join!(house(true), house(false));
    for (who, same) in [(&with.parents, &without.parents), (&with.admin, &without.admin)] {
        for ((path, found, answer), (_, expected, _)) in with.seen(who).await.iter().zip(without.seen(same).await) {
            assert_eq!(*found, expected, "{path}");
            let text = answer.to_string().to_lowercase();
            assert!(!text.contains("own\"") && !text.contains("secr") && !text.contains("faust"), "{path}: {text}");
        }
    }
    let all: BTreeSet<String> = with.seen(&with.bo).await.into_iter().flat_map(|(_, found, _)| found).collect();
    for id in ["movie:name:faust:1926", "movie:name:metropolis:1927", "live:de:chaine secrete"] {
        assert!(all.contains(id), "{id} in {all:?}");
    }
    let mine = with.get(&with.bo, "title?profile=2&id=movie:name:metropolis:1927").await;
    assert_eq!(mine["versions"].as_array().unwrap().len(), 2, "both sources");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_personal_source_plays_only_for_its_account_and_first() {
    let house = house(true).await;
    for (who, title) in [(&house.parents, "movie:name:faust:1926"), (&house.admin, "live:de:chaine secrete")] {
        assert_eq!(house.play(who, title).await.0, 409, "{title}");
    }
    let total = || house.connections.each_ref().map(|c| c.counts().total);
    assert_eq!(total(), [0, 0]);

    let (status, playing) = house.play(&house.bo, "movie:name:metropolis:1927").await;
    assert_eq!(status, 200, "{playing}");
    let [everyone, own] = total();
    assert!(everyone == 0 && own > 0, "the other one stays free: {:?}", total());
    let (status, playing) = house.play(&house.parents, "movie:name:metropolis:1927").await;
    assert_eq!(status, 200, "{playing}");
    assert!(total()[0] > 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_personal_source_leaves_with_its_account() {
    let house = house(true).await;
    let account = format!("{}/api/accounts/{}", house.address, house.bo_account);
    assert_eq!(house.admin.delete(account).send().await.unwrap().status(), 204);
    let sources = house.get(&house.admin, "sources").await;
    assert_eq!(sources.as_array().unwrap().iter().map(|s| &s["name"]).collect::<Vec<_>>(), ["Everyone"]);
    assert_eq!(house.films(&house.admin).await, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_source_can_become_personal() {
    let house = house(false).await;
    assert_eq!((house.films(&house.bo).await, house.films(&house.parents).await), (2, 2));
    // Its address does not answer: what it brought must change hands anyway.
    let source = json!({"name": "Everyone", "url": "http://127.0.0.1:1", "username": "a", "password": "b", "streams": 1, "account": house.bo_account});
    let saved = house.admin.post(format!("{}/api/sources", house.address)).json(&source).send().await.unwrap();
    assert_eq!(saved.status(), 202);
    assert_eq!((house.films(&house.bo).await, house.films(&house.parents).await), (2, 0));
}
