//! Who may use a source, and what the people of an account learn of the others:
//! nothing.

use canapp::accounts::{AccountKind, Hashed};
use canapp::api::{App, router};
use canapp::catalogue::Catalogue;
use canapp::catalogue::entry::Entry;
use canapp::catalogue::rules::Rules;
use canapp::sources::{NewSource, Saved};
use canapp::store::{Search, Store, Viewer};
use fake_provider::{Connections, PASSWORD, Provider, USERNAME, film, start};
use reqwest::{Client, Method};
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
    /// The address of the source for everyone.
    everyone: String,
}

/// Three accounts; the second source is only for Bo's.
async fn house(with_own: bool) -> House {
    let mut store = Store::temporary(Rules::default()).unwrap();
    // The fake providers are on this machine.
    store.allow_local_sources();
    let store = Catalogue::new(store).unwrap();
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
    let everyone = start(everyone).await;
    let house = House { address, admin, bo, bo_account, parents, connections, everyone };
    assert_eq!(house.add(&house.admin, "Everyone", &house.everyone).await, 202);
    if with_own {
        assert_eq!(house.add(&house.bo, "Own", &start(own).await).await, 202);
    }
    house
}

/// A source at this address.
fn source(name: &str, url: &str) -> Value {
    json!({"name": name, "url": url, "username": USERNAME, "password": PASSWORD, "streams": 1})
}

/// Without what is different on two servers: the numbers of the files, and the
/// times of the programmes.
fn comparable(answer: &Value) -> Value {
    match answer {
        Value::Object(o) => o
            .iter()
            .filter(|(name, v)| !(v.is_number() && ["id", "start", "stop"].contains(&name.as_str())))
            .map(|(name, v)| (name.clone(), comparable(v)))
            .collect(),
        Value::Array(a) => a.iter().map(comparable).collect(),
        other => other.clone(),
    }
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
    async fn send(&self, who: &Client, method: Method, path: &str, body: Value) -> u16 {
        let sent = who.request(method, format!("{}/api/{path}", self.address)).json(&body).send().await;
        sent.unwrap().status().as_u16()
    }

    /// Adds a source for someone, and waits until it was read.
    async fn add(&self, who: &Client, name: &str, url: &str) -> u16 {
        let status = self.send(who, Method::POST, "sources", source(name, url)).await;
        for _ in 0..200 {
            let sources = self.get(who, "sources").await;
            if sources.as_array().unwrap().iter().all(|s| s["refreshed"].is_i64() && s["refreshing"] == false) {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the source was not read")
    }

    /// The number of someone's first source.
    async fn source(&self, who: &Client) -> i64 {
        self.get(who, "sources").await[0]["id"].as_i64().unwrap()
    }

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
        self.play_on("one", who, title).await
    }

    async fn play_on(&self, player: &str, who: &Client, title: &str) -> (u16, Value) {
        let profile = self.profile(who).await;
        let ask =
            json!({"profile": profile, "title": title, "codecs": ["h264"], "player": format!("{profile} {player}")});
        let answer = who.post(format!("{}/api/play", self.address)).json(&ask).send().await.unwrap();
        (answer.status().as_u16(), answer.json().await.unwrap())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_else_sees_a_personal_source() {
    let (with, without) = tokio::join!(house(true), house(false));
    for (who, same) in [(&with.parents, &without.parents), (&with.admin, &without.admin)] {
        for ((path, found, answer), (_, expected, plain)) in with.seen(who).await.iter().zip(without.seen(same).await) {
            assert_eq!(*found, expected, "{path}");
            // Not even how many versions there are.
            assert_eq!(comparable(answer), comparable(&plain), "{path}");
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
    assert_eq!(house.films(&house.parents).await, 2);
    assert_eq!(house.films(&house.admin).await, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_administrator_chooses_who_uses_a_source() {
    let house = house(false).await;
    let path = format!("sources/{}", house.source(&house.admin).await);
    assert_eq!((house.films(&house.bo).await, house.films(&house.parents).await), (2, 2));
    // The login is not given again, and what it brought changes hands at once.
    let only_bo = json!({"name": "Renamed", "streams": 1, "accounts": [house.bo_account]});
    assert_eq!(house.send(&house.admin, Method::PUT, &path, only_bo).await, 202);
    let films = async || (house.films(&house.bo).await, house.films(&house.parents).await);
    assert_eq!(films().await, (2, 0));
    assert_eq!(house.play(&house.parents, "movie:name:metropolis:1927").await.0, 409);
    assert_eq!(house.play(&house.bo, "movie:name:metropolis:1927").await.0, 200, "its login is still known");
    let listed = house.get(&house.admin, "sources").await;
    assert_eq!((&listed[0]["name"], &listed[0]["accounts"]), (&json!("Renamed"), &json!([house.bo_account])));

    // Those who come later only get what is for everyone.
    add_account(&house.address, &house.admin, "Dee", false).await;
    let dee = enter(&house.address, "Dee", SECRET).await;
    add_person(&house.address, &dee, person("Dee")).await;
    assert_eq!(house.films(&dee).await, 0);
    let everyone = json!({"name": "Renamed", "streams": 1, "accounts": null});
    assert_eq!(house.send(&house.admin, Method::PUT, &path, everyone).await, 202);
    assert_eq!((films().await, house.films(&dee).await), ((2, 2), 2));
    add_account(&house.address, &house.admin, "Eli", false).await;
    let eli = enter(&house.address, "Eli", SECRET).await;
    add_person(&house.address, &eli, person("Eli")).await;
    assert_eq!(house.films(&eli).await, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn accounts_take_care_of_their_own_sources_only() {
    let house = house(true).await;
    let (everyone, own) = (house.source(&house.admin).await, house.source(&house.bo).await);
    // Nobody hears of the others, not even the administrator.
    for (who, expected) in
        [(&house.admin, json!(["Everyone"])), (&house.bo, json!(["Own"])), (&house.parents, json!([]))]
    {
        let sources = house.get(who, "sources").await;
        let names: Vec<_> = sources.as_array().unwrap().iter().map(|s| s["name"].clone()).collect();
        assert_eq!(json!(names), expected);
    }
    for (who, id) in [(&house.parents, own), (&house.admin, own), (&house.parents, everyone), (&house.bo, everyone)] {
        let change = json!({"name": "Mine now", "streams": 1});
        assert_eq!(house.send(who, Method::PUT, &format!("sources/{id}"), change).await, 404);
        assert_eq!(house.send(who, Method::POST, &format!("sources/{id}/refresh"), json!({})).await, 404);
        assert_eq!(house.send(who, Method::DELETE, &format!("sources/{id}"), json!({})).await, 404);
    }
    // The same name elsewhere is no conflict, and says nothing.
    assert_eq!(house.add(&house.parents, "Own", &house.everyone).await, 202);
    assert_eq!(house.add(&house.parents, "Own", &house.everyone).await, 409);
    // Who may use it is not theirs to say.
    let shared = json!({"name": "Own", "streams": 1, "accounts": null});
    assert_eq!(house.send(&house.bo, Method::PUT, &format!("sources/{own}"), shared).await, 202);
    assert_eq!(house.films(&house.admin).await, 2);
    let cards = house.get(&house.admin, "accounts").await;
    assert_eq!(cards.as_array().unwrap().iter().map(|a| a["sources"].clone()).collect::<Vec<_>>(), [0, 1, 1]);
    assert_eq!(house.send(&house.bo, Method::DELETE, &format!("sources/{own}"), json!({})).await, 204);
    assert_eq!(house.films(&house.bo).await, 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_can_be_kept_from_adding_sources() {
    let house = house(true).await;
    let rights = format!("accounts/{}/rights", house.bo_account);
    let no = json!({"may_add_sources": false, "screens": null});
    assert_eq!(house.send(&house.bo, Method::PUT, &rights, no.clone()).await, 404);
    assert_eq!(house.send(&house.admin, Method::PUT, "accounts/1/rights", no.clone()).await, 404);
    assert_eq!(house.send(&house.admin, Method::PUT, &rights, no).await, 204);
    assert_eq!(house.get(&house.bo, "door").await["account"]["may_add_sources"], false);
    let own = house.source(&house.bo).await;
    assert_eq!(house.send(&house.bo, Method::POST, "sources", source("Other", &house.everyone)).await, 404);
    let change = source("Own", &house.everyone);
    assert_eq!(house.send(&house.bo, Method::PUT, &format!("sources/{own}"), change).await, 404);
    // What is there stays, until they remove it.
    assert_eq!(house.films(&house.bo).await, 3);
    assert_eq!(house.send(&house.bo, Method::DELETE, &format!("sources/{own}"), json!({})).await, 204);
}

#[tokio::test(flavor = "multi_thread")]
async fn who_uses_the_screens_is_only_said_inside_an_account() {
    let house = house(false).await;
    let [film, other] = ["movie:name:metropolis:1927", "movie:name:le voyage dans la lune:1902"];
    let (status, playing) = house.play(&house.bo, film).await;
    assert_eq!(status, 200, "{playing}");
    let (status, refused) = house.play(&house.parents, other).await;
    assert_eq!((status, refused), (409, json!({"reason": "busy", "watching": []})));
    assert_eq!(house.play(&house.admin, other).await.1["watching"], json!([]));
    assert_eq!(house.play_on("two", &house.bo, other).await.1["watching"], json!(["Bo"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subscription_added_twice_is_counted_once() {
    let house = house(false).await;
    let film = "movie:name:metropolis:1927";
    assert_eq!(house.add(&house.bo, "The same", &format!("{}/", house.everyone)).await, 202);
    let (status, playing) = house.play(&house.parents, film).await;
    assert_eq!(status, 200, "{playing}");
    assert_eq!(house.play(&house.bo, film).await.1["reason"], "busy");
    assert_eq!(house.connections[0].counts().refused, 0, "the source was not even asked");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_has_so_many_screens() {
    let house = house(true).await;
    let path = format!("sources/{}", house.source(&house.admin).await);
    let more = json!({"name": "Everyone", "streams": 3});
    assert_eq!(house.send(&house.admin, Method::PUT, &path, more).await, 202);
    let rights = json!({"may_add_sources": true, "screens": 1});
    for account in [house.bo_account, house.bo_account + 1] {
        let path = format!("accounts/{account}/rights");
        assert_eq!(house.send(&house.admin, Method::PUT, &path, rights.clone()).await, 204);
    }
    // At the same moment too, only one gets it.
    let channel = "live:fr:chaine une";
    let (one, two) =
        tokio::join!(house.play_on("one", &house.parents, channel), house.play_on("two", &house.parents, channel));
    let (playing, refused) = if one.0 == 200 { (one.1, two) } else { (two.1, one) };
    assert_eq!(refused, (409, json!({"reason": "busy", "watching": ["Cy"]})));
    let stop = format!("stop/{}", playing["id"].as_str().unwrap());
    assert_eq!(house.send(&house.parents, Method::POST, &stop, json!({})).await, 204);
    let (status, playing) = house.play_on("two", &house.parents, channel).await;
    assert_eq!(status, 200, "{playing}");
    // The fake provider only has one connection.
    let stop = format!("stop/{}", playing["id"].as_str().unwrap());
    assert_eq!(house.send(&house.parents, Method::POST, &stop, json!({})).await, 204);

    // Their own source is not counted.
    let film = "movie:name:le voyage dans la lune:1902";
    assert_eq!(house.play_on("one", &house.bo, "movie:name:faust:1926").await.0, 200);
    assert_eq!(house.play_on("two", &house.bo, film).await.0, 200);
    assert_eq!(house.play_on("three", &house.bo, film).await.1["reason"], "busy");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_accounts_add_stays_out_of_this_network() {
    let store = Catalogue::new(Store::temporary(Rules::default()).unwrap()).unwrap();
    let app = App::new(store.clone(), "http://127.0.0.1:1").await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router(app, None)).await });
    let admin = enter(&address, "Ana", SECRET).await;
    add_account(&address, &admin, "Bo", false).await;
    let bo = enter(&address, "Bo", SECRET).await;
    let add = async |who: &Client, url: &str| {
        let sent = who.post(format!("{address}/api/sources")).json(&source(url, url)).send().await;
        sent.unwrap().status().as_u16()
    };
    for inside in ["http://127.0.0.1:1", "http://192.168.1.1", "http://[::1]:1", "file:///etc", "nothing"] {
        assert_eq!(add(&bo, inside).await, 422, "{inside}");
    }
    assert_eq!(add(&admin, "http://127.0.0.1:1").await, 202);
    // A name only tells when it is looked up.
    assert_eq!(add(&bo, "http://localhost:1").await, 202);
    for _ in 0..200 {
        let error = store.read().sources(Some(2)).unwrap()[0].error.clone();
        if let Some(error) = error {
            assert!(!error.contains(PASSWORD), "{error}");
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("it should have failed")
}

/// A private source must not even show in how a shared film is described.
#[test]
fn a_title_is_described_by_the_sources_one_may_use() {
    let mut store = Store::temporary(Rules::default()).unwrap();
    for name in ["Ana", "Bo", "Cy"] {
        store.add_account(name, &Hashed::nobody(), AccountKind::Personal).unwrap();
    }
    let film = |image: &str, category: &str| -> Vec<Entry> {
        serde_json::from_value(json!([{"kind": "movie", "remote_id": "1", "name": "Metropolis (1927)",
            "image": image, "category": category, "details": {"plot": format!("Told by {image}")}}]))
        .unwrap()
    };
    let new = |name: &str, accounts: Option<Vec<i64>>| NewSource {
        name: name.into(),
        url: "http://tv.example".into(),
        username: "a".into(),
        password: "b".into(),
        market: None,
        streams: 1,
        accounts,
    };
    let mut add = |owner, name: &str, accounts| match store.save_source(owner, None, &new(name, accounts)).unwrap() {
        Saved::Done(id) => id,
        refused => panic!("{refused:?}"),
    };
    let (own, reserved, common) =
        (add(Some(2), "Own", None), add(None, "Reserved", Some(vec![3])), add(None, "Common", None));
    for (id, image) in [(own, "http://own/"), (reserved, "http://reserved/"), (common, "http://common/")] {
        store.import_into(id, &film(image, "SCIENCE-FICTION"), false).unwrap();
    }
    let store = Catalogue::new(store).unwrap();
    for (account, versions, hidden) in [(1, 1, vec!["own", "reserved"]), (2, 2, vec!["reserved"]), (3, 2, vec!["own"])]
    {
        let store = store.seen_by(Viewer { account, child: false });
        let found = store.search(Search { text: "metropolis", limit: 9, ..Default::default() }).unwrap();
        assert_eq!((found.len(), found[0].versions), (1, versions), "account {account}");
        let page = format!("{:?}", store.page(0, &found[0].id).unwrap());
        assert!(!hidden.iter().any(|h| page.to_lowercase().contains(&format!("{h}/"))), "account {account}: {page}");
        assert_eq!(store.versions(&found[0].id).unwrap().len(), versions);
    }
}
