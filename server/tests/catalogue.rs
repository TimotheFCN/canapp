//! What someone browsing the catalogue should see, from sources to search.

use canapp::catalogue::Catalogue;
use canapp::catalogue::entry::{Entry, Kind, Programme};
use canapp::catalogue::identify::{Doubt, Known};
use canapp::catalogue::rules::{Hdr, Quality, Rules};
use canapp::sources::NewSource;
use canapp::sources::xtream::{Client, Login};
use canapp::store::{Search, Store, Title};
use fake_provider::{PASSWORD, Provider, USERNAME, first, second, start};

async fn fetch(provider: Provider) -> anyhow::Result<Vec<Entry>> {
    let login =
        Login { url: start(provider).await, username: USERNAME.into(), password: PASSWORD.into(), public: false };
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

#[test]
fn a_channel_of_one_show_is_not_a_general_channel_and_unknown_ones_come_last() {
    let mut store = Store::temporary(Rules::default()).unwrap();
    let now = canapp::store::now();
    let names = [
        ("FR | LE GRAND JEU FHD", None),
        ("FR | CHAÎNE DEUX", None),
        ("FR | CANAL OUEST", None),
        ("FR | CHAÎNE UNE FHD", Some("une.fr")),
        ("DE | LE GRAND JEU", None),
        ("DE | CANAL OUEST", Some("ouest.de")),
    ];
    let entry = |(i, (name, guide)): (usize, &(&str, Option<&str>))| -> Entry {
        let category = format!("{} TNT", &name[..2]);
        serde_json::from_value(serde_json::json!({
            "kind": "live", "remote_id": i.to_string(), "name": name, "category": category, "guide": guide
        }))
        .unwrap()
    };
    let entries: Vec<Entry> = names.iter().enumerate().map(entry).collect();
    let programme = |guide: &str, title: &str, hour: i64| Programme {
        guide: guide.into(),
        start: now + hour * 3600,
        stop: now + (hour + 1) * 3600,
        title: title.into(),
        subtitle: None,
        description: None,
    };
    let topics = |store: &Store, market: &str| -> Vec<(String, String)> {
        let channels = store.channels(1, market, false).unwrap();
        channels.into_iter().map(|c| (c.title.name, c.topic.unwrap_or_default())).collect()
    };
    let is = |list: &[(&str, &str)]| list.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect::<Vec<_>>();
    store.import("first", None, &entries, false).unwrap();
    // "Canal Ouest" is a true channel, even if another one shows it.
    let guide = [
        programme("une.fr", "Le Grand Jeu", 0),
        programme("une.fr", "Canal Ouest", 1),
        programme("une.fr", "Chaîne deux, le débat", 2),
        programme("ouest.de", "Heute", 0),
    ];
    store.set_guide(1, &guide).unwrap();
    let french = [
        ("CHAÎNE UNE", "general"),
        ("LE GRAND JEU", "nonstop"),
        ("CHAÎNE DEUX", "general"),
        ("CANAL OUEST", "general"),
    ];
    assert_eq!(topics(&store, "fr"), is(&french));
    // Nobody shows it there.
    assert!(topics(&store, "de").contains(&("LE GRAND JEU".into(), "general".into())));
    // The next import does not forget it.
    store.import("first", None, &entries, false).unwrap();
    assert_eq!(topics(&store, "fr"), is(&french));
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
    let login =
        Login { url: start(first()).await, username: USERNAME.into(), password: "hunter2".into(), public: false };
    let error = format!("{:#}", Client::new(login).unwrap().catalogue().await.unwrap_err());
    assert!(error.contains("refused the login"), "{error}");
    let login = Login {
        url: "http://127.0.0.1:1".into(),
        username: USERNAME.into(),
        password: "hunter2".into(),
        public: false,
    };
    let error = format!("{:#}", Client::new(login).unwrap().catalogue().await.unwrap_err());
    assert!(!error.contains("hunter2"), "{error}");
}

#[tokio::test]
async fn removing_a_source_removes_only_its_versions() {
    let mut store = both().await;
    let before = find(&store, "metropolis", Kind::Movie)[0].id.clone();
    assert!(store.remove_source(None, 1).unwrap());
    let after = find(&store, "metropolis", Kind::Movie);
    assert_eq!((after[0].id.as_str(), after[0].versions), (before.as_str(), 1));
}

#[test]
fn logins_are_unreadable_without_their_key() {
    let folder = tempfile::tempdir().unwrap();
    let (db, key) = (folder.path().join("a.db"), folder.path().join("a.key"));
    let mut store = Store::open(&db, &key, Rules::default()).unwrap();
    let source = NewSource {
        name: "Home".into(),
        url: "http://secret-place.example".into(),
        username: "secret-name".into(),
        password: "secret-word".into(),
        market: None,
        streams: 1,
        accounts: None,
    };
    store.save_source(None, None, &source).unwrap();
    store.set_setting("metadata-token", Some("secret-token")).unwrap();
    drop(store);
    for file in std::fs::read_dir(folder.path()).unwrap() {
        let path = file.unwrap().path();
        let content = std::fs::read(&path).unwrap();
        assert!(!content.windows(6).any(|w| w == b"secret"), "{}", path.display());
    }

    let store = Store::open(&db, &key, Rules::default()).unwrap();
    assert_eq!(store.login(1).unwrap().unwrap().password, "secret-word");
    assert_eq!(store.setting("metadata-token").unwrap().as_deref(), Some("secret-token"));
    let mut other = Store::open(&db, &folder.path().join("b.key"), Rules::default()).unwrap();
    assert!(other.login(1).is_err() && other.setting("metadata-token").is_err());
    // The catalogue is still there, and the login can be given again.
    assert!(other.sources(None).unwrap()[0].playable);
    other.save_source(None, Some(1), &source).unwrap();
    assert!(other.login(1).unwrap().is_some());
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

#[tokio::test]
async fn an_evening_is_its_long_programmes() {
    let mut store = both().await;
    let channel = find(&store, "chaine une", Kind::Live).into_iter().find(|t| t.guide.is_some()).unwrap();
    let evening = 1_800_000_000;
    let programme = |after: i64, minutes: i64, title: &str| Programme {
        guide: channel.guide.clone().unwrap(),
        start: evening + after * 60,
        stop: evening + (after + minutes) * 60,
        title: title.into(),
        subtitle: None,
        description: None,
    };
    let programmes = [
        programme(-45, 50, "News"),
        programme(5, 10, "Weather"),
        programme(20, 110, "Film"),
        programme(130, 5, "Games"),
        programme(135, 60, "Talk"),
        programme(195, 60, "Late film"),
    ];
    store.set_guide(1, &programmes).unwrap();
    let evenings = store.evening(channel.market.as_deref().unwrap(), evening).unwrap();
    let titles: Vec<_> = evenings[&channel.id].iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Film", "Talk"]);
}

#[tokio::test]
async fn a_channel_shows_one_thing_at_a_time() {
    let mut store = both().await;
    let channel = find(&store, "chaine une", Kind::Live).into_iter().find(|t| t.guide.is_some()).unwrap();
    let day = canapp::store::now() + 3600;
    let mut shown = |programmes: &[(i64, i64, &str)]| -> Vec<(i64, i64, String)> {
        let of = |&(from, to, title): &(i64, i64, &str)| Programme {
            guide: channel.guide.clone().unwrap(),
            start: day + from * 60,
            stop: day + to * 60,
            title: title.into(),
            subtitle: None,
            description: None,
        };
        store.set_guide(1, &programmes.iter().map(of).collect::<Vec<_>>()).unwrap();
        let programmes = store.schedule(&channel.id).unwrap().programmes;
        programmes.into_iter().map(|p| ((p.start - day) / 60, (p.stop - day) / 60, p.title)).collect()
    };
    let is = |list: &[(i64, i64, &str)]| -> Vec<_> { list.iter().map(|&(a, b, t)| (a, b, t.to_owned())).collect() };

    // The same afternoon, told twice.
    let twice =
        [(0, 11, "A"), (4, 6, "A"), (6, 17, "B"), (11, 13, "B"), (13, 24, "C"), (17, 24, "C"), (24, 60, "Film")];
    assert_eq!(shown(&twice), is(&[(0, 11, "A"), (11, 13, "B"), (13, 24, "C"), (24, 60, "Film")]));
    // Hours that are only imprecise hide nothing.
    assert_eq!(shown(&[(0, 65, "Film"), (60, 90, "News")]), is(&[(0, 60, "Film"), (60, 90, "News")]));
    // Nor does the name of a whole day.
    let named = shown(&[(0, 600, "Day"), (300, 330, "News"), (330, 600, "Film"), (600, 660, "Night")]);
    assert_eq!(named, is(&[(0, 300, "Day"), (300, 330, "News"), (330, 600, "Film"), (600, 660, "Night")]));
}

#[tokio::test]
async fn a_new_guide_keeps_the_past_that_can_be_watched() {
    let mut store = both().await;
    let now = canapp::store::now();
    let channels = store.search(Search { kind: Some(Kind::Live), limit: 100, ..Default::default() }).unwrap();
    let days = |t: &Title| store.versions(&t.id).unwrap().iter().map(|v| v.catchup_days).max().unwrap_or(0);
    let with_guide = || channels.iter().filter(|t| t.guide.is_some());
    let kept = with_guide().find(|t| days(t) > 0).unwrap().clone();
    let not_kept = with_guide().find(|t| days(t) == 0).unwrap().clone();
    let programme = |channel: &Title, hours: i64, title: &str| Programme {
        guide: channel.guide.clone().unwrap(),
        start: now + hours * 3600,
        stop: now + (hours + 1) * 3600,
        title: title.into(),
        subtitle: None,
        description: None,
    };
    let guide = |hours: i64, title: &str| [programme(&kept, hours, title), programme(&not_kept, hours, title)];
    let [a, b] = [guide(-24 * 60, "too old"), guide(-20, "yesterday")];
    store.set_guide(1, &[a, b, guide(5, "cancelled")].concat()).unwrap();
    store.set_guide(1, &guide(6, "tonight")).unwrap();
    let titles =
        |t: &Title| -> Vec<String> { store.schedule(&t.id).unwrap().programmes.into_iter().map(|p| p.title).collect() };
    assert_eq!(titles(&kept), ["yesterday", "tonight"]);
    assert_eq!(titles(&not_kept), ["tonight"]);
}

#[tokio::test]
async fn a_search_finds_what_people_made() {
    let mut store = both().await;
    let mut moon = known(Kind::Movie, 775, &["Le Voyage dans la Lune"], 1902);
    moon.about.details.director = Some("Georges Méliès".into());
    moon.about.details.cast = vec!["Une Actrice".into(), "Monsieur Metropolis".into()];
    // At once, and still after everything is computed again.
    store.save_known(Kind::Movie, 775, "fr", Some(&moon)).unwrap();
    for _ in 0..2 {
        assert_eq!(names(&find(&store, "george melies", Kind::Movie)), ["Le Voyage dans la Lune"]);
        assert_eq!(names(&find(&store, "voyage actrice", Kind::Movie)), ["Le Voyage dans la Lune"]);
        assert_eq!(names(&find(&store, "metropolis", Kind::Movie)), ["Metropolis", "Le Voyage dans la Lune"]);
        store.learn(&[]).unwrap();
    }

    // The same person comes before the same genre.
    let mut general = known(Kind::Movie, 961, &["Le Mécano de la Générale"], 1926);
    for film in [&mut moon, &mut general] {
        film.about.image = Some("poster".into());
        film.about.details.genres = vec!["comedy".into()];
    }
    let mut metropolis = known(Kind::Movie, 19, &["Metropolis"], 1927);
    metropolis.about = general.about.clone();
    general.about.details.cast = vec!["Une actrice".into()];
    store.learn(&[moon, general, metropolis]).unwrap();
    let similar = store.similar(&find(&store, "voyage", Kind::Movie)[0].id).unwrap();
    assert_eq!(names(&similar)[..2], ["Le Mécano de la Générale", "Metropolis"]);
}
