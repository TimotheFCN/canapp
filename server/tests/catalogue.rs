//! What someone browsing the catalogue should see, from sources to search.

use canapp::catalogue::Catalogue;
use canapp::entry::{Entry, Kind};
use canapp::identify::{Doubt, Known};
use canapp::rules::{Hdr, Quality, Rules};
use canapp::sources::NewSource;
use canapp::store::{Search, Store, Title};
use canapp::xtream::{Client, Login};
use fake_provider::{PASSWORD, Provider, USERNAME, first, second, start};

async fn fetch(provider: Provider) -> anyhow::Result<Vec<Entry>> {
    let login = Login { url: start(provider).await, username: USERNAME.into(), password: PASSWORD.into() };
    Client::new(login)?.catalogue().await
}

fn known(kind: Kind, tmdb: u32, titles: &[&str], year: u16) -> Known {
    Known {
        kind,
        tmdb,
        titles: titles.iter().map(|t| t.to_string()).collect(),
        year: Some(year),
        about: Default::default(),
    }
}

/// Both sources and the metadata of their films.
async fn both() -> Store {
    let mut store = Store::temporary(Rules::default()).unwrap();
    store.import("first", None, &fetch(first()).await.unwrap(), false).unwrap();
    store.import("second", Some("de"), &fetch(second()).await.unwrap(), false).unwrap();
    store
        .learn(&[
            known(Kind::Movie, 775, &["Le Voyage dans la Lune", "A Trip to the Moon"], 1902),
            known(Kind::Movie, 19, &["Metropolis"], 1927),
            known(Kind::Movie, 653, &["Nosferatu le vampire", "Nosferatu, eine Symphonie des Grauens"], 1922),
            known(Kind::Movie, 961, &["Le Mécano de la Générale", "The General"], 1926),
            known(Kind::Series, 29146, &["Les Vampires"], 1915),
        ])
        .unwrap();
    store
}

fn find(store: &Store, text: &str, kind: Kind) -> Vec<Title> {
    store.search(Search { text, kind: Some(kind), limit: 50, ..Default::default() }).unwrap()
}

fn names(titles: &[Title]) -> Vec<&str> {
    titles.iter().map(|t| t.name.as_str()).collect()
}

#[tokio::test]
async fn one_card_per_film_across_sources_languages_and_wrong_ids() {
    let store = both().await;
    let all = find(&store, "", Kind::Movie);
    assert_eq!(
        all.iter().map(|t| (t.name.as_str(), t.versions)).collect::<Vec<_>>(),
        [
            ("Le Mécano de la Générale", 1),
            ("Le Voyage dans la Lune", 3),
            ("Metropolis", 4),
            ("Nosferatu le vampire", 3)
        ]
    );
    // Found by any of its names, with or without accents.
    assert_eq!(names(&find(&store, "trip moon", Kind::Movie)), ["Le Voyage dans la Lune"]);
    assert_eq!(names(&find(&store, "mecano general", Kind::Movie)), ["Le Mécano de la Générale"]);
}

#[tokio::test]
async fn versions_are_described_and_the_best_comes_first() {
    let store = both().await;
    let metropolis = &find(&store, "metropolis", Kind::Movie)[0];
    let versions = store.versions(&metropolis.id).unwrap();
    assert_eq!((versions[0].quality, versions[1].quality), (Some(Quality::Uhd), Some(Quality::Uhd)));
    let vision = versions.iter().find(|v| v.hdr == Some(Hdr::DolbyVision)).expect("the category says Dolby Vision");
    assert_eq!(vision.doubt, Some(Doubt::WrongId));
    assert!(
        versions
            .iter()
            .any(|v| v.hdr == Some(Hdr::Hdr10Plus) && v.source == "second" && v.market.as_deref() == Some("de"))
    );
    assert_eq!(versions.iter().filter(|v| v.subtitled).count(), 1);
}

#[tokio::test]
async fn channels_merge_by_name_and_country_only() {
    let store = both().await;
    let channels = find(&store, "", Kind::Live);
    let mut seen: Vec<_> =
        channels.iter().map(|t| (t.name.as_str(), t.market.as_deref(), t.versions, t.event)).collect();
    seen.sort();
    assert_eq!(
        seen,
        [
            ("CHAÎNE UNE", Some("ar"), 1, false),
            ("CHAÎNE UNE", Some("fr"), 4, false),
            ("CHAÎNE UNE+", Some("fr"), 1, false),
            ("KANAL EINS", Some("de"), 1, false),
            ("RING EVENTS 1", Some("fr"), 1, true),
            ("STADE LIVE 3", Some("fr"), 2, true),
            ("STADE LIVE 4", Some("fr"), 1, true),
        ]
    );
    // The guide shared by Live 3 and Live 4 is wrong for one of them.
    assert!(channels.iter().filter(|t| t.name.starts_with("STADE")).all(|t| t.guide.is_none()));
    assert!(channels.iter().any(|t| t.name == "CHAÎNE UNE" && t.guide.as_deref() == Some("une.fr")));
}

#[tokio::test]
async fn the_home_country_comes_first() {
    let store = both().await;
    for home in ["fr", "ar"] {
        let found =
            store.search(Search { text: "chaine une", home: Some(home), limit: 10, ..Default::default() }).unwrap();
        assert_eq!(found[0].market.as_deref(), Some(home));
    }
}

#[tokio::test]
async fn a_failed_refresh_changes_nothing() {
    for action in ["get_vod_streams", "get_series", "get_live_streams"] {
        assert!(fetch(Provider { broken: Some(action), ..first() }).await.is_err(), "{action}");
    }
    let mut store = Store::temporary(Rules::default()).unwrap();
    let many: Vec<Entry> = (0..200)
        .map(|i| {
            serde_json::from_value(
                serde_json::json!({"kind": "movie", "remote_id": i.to_string(), "name": format!("Film {i} (1920)")}),
            )
            .unwrap()
        })
        .collect();
    store.import("s", None, &many, false).unwrap();
    assert!(store.import("s", None, &many[..20], false).is_err());
    assert_eq!(find(&store, "film 150", Kind::Movie).len(), 1);
    store.import("s", None, &many[..20], true).unwrap();
    assert_eq!(find(&store, "film 150", Kind::Movie).len(), 0);
}

#[tokio::test]
async fn a_wrong_password_is_reported_without_showing_it() {
    let login = Login { url: start(first()).await, username: USERNAME.into(), password: "hunter2".into() };
    let error = format!("{:#}", Client::new(login).unwrap().catalogue().await.unwrap_err());
    assert!(error.contains("refused the login"), "{error}");
    let login = Login { url: "http://127.0.0.1:1".into(), username: USERNAME.into(), password: "hunter2".into() };
    let error = format!("{:#}", Client::new(login).unwrap().catalogue().await.unwrap_err());
    assert!(!error.contains("hunter2"), "{error}");
}

#[tokio::test]
async fn removing_a_source_removes_only_its_versions() {
    let mut store = both().await;
    let before = find(&store, "metropolis", Kind::Movie)[0].id.clone();
    store.remove_source("first").unwrap();
    let after = find(&store, "metropolis", Kind::Movie);
    assert_eq!((after[0].id.as_str(), after[0].versions), (before.as_str(), 1));
}

#[test]
fn logins_are_unreadable_without_their_key() {
    let folder = tempfile::tempdir().unwrap();
    let (db, key) = (folder.path().join("a.db"), folder.path().join("a.key"));
    let store = Store::open(&db, &key, Rules::default()).unwrap();
    let source = NewSource {
        name: "Home".into(),
        url: "http://secret-place.example".into(),
        username: "secret-name".into(),
        password: "secret-word".into(),
        market: None,
        streams: 1,
    };
    store.save_source(&source).unwrap();
    store.set_setting("metadata-token", Some("secret-token")).unwrap();
    drop(store);
    for file in std::fs::read_dir(folder.path()).unwrap() {
        let path = file.unwrap().path();
        let content = std::fs::read(&path).unwrap();
        assert!(!content.windows(6).any(|w| w == b"secret"), "{}", path.display());
    }

    let store = Store::open(&db, &key, Rules::default()).unwrap();
    assert_eq!(store.login("Home").unwrap().unwrap().0.password, "secret-word");
    assert_eq!(store.setting("metadata-token").unwrap().as_deref(), Some("secret-token"));
    let other = Store::open(&db, &folder.path().join("b.key"), Rules::default()).unwrap();
    assert!(other.login("Home").is_err() && other.setting("metadata-token").is_err());
    // The catalogue is still there, and the login can be given again.
    assert!(other.sources().unwrap()[0].playable);
    other.save_source(&source).unwrap();
    assert!(other.login("Home").unwrap().is_some());
}

/// Matching a large catalogue again takes seconds, which nobody should notice.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn reading_continues_while_the_catalogue_changes() {
    let shared = Catalogue::new(Store::temporary(Rules::default()).unwrap()).unwrap();
    let entries = fetch(first()).await.unwrap();
    let (started, begun) = std::sync::mpsc::channel();
    let (finish, finished) = std::sync::mpsc::channel::<()>();
    let changing = tokio::spawn({
        let shared = shared.clone();
        async move {
            let change = move |store: &mut Store| {
                store.import("first", None, &entries, false)?;
                started.send(())?;
                Ok(finished.recv()?)
            };
            shared.write(change).await
        }
    });
    tokio::task::spawn_blocking(move || begun.recv().unwrap()).await.unwrap();
    // The one who changes it still holds it, and there is only one thread for
    // requests.
    assert!(!find(&shared.read(), "metropolis", Kind::Movie).is_empty());
    finish.send(()).unwrap();
    changing.await.unwrap().unwrap();
    assert!(shared.read().match_again().is_err(), "the reader changes nothing");
}
