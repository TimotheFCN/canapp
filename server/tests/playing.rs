//! Playing from a source that counts connections, as they all do.

use canapp::accounts::profiles::Watch;
use canapp::api::{App, router};
use canapp::catalogue::entry::Kind;
use canapp::catalogue::identify::Doubt;
use canapp::catalogue::rules::Rules;
use canapp::catalogue::{Catalogue, Shared};
use canapp::sources::NewSource;
use canapp::store::{Search, Store};
use fake_provider::{Broadcast, Connections, Fault, PASSWORD, Provider, USERNAME, film, first, start};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

mod home;
use home::{SECRET, add_account, add_person, enter, person};

struct House {
    address: String,
    http: reqwest::Client,
    admin: reqwest::Client,
    connections: Connections,
    store: Shared,
}

/// Made once for all tests.
static FILM: LazyLock<(tempfile::TempDir, PathBuf)> = LazyLock::new(|| {
    let folder = tempfile::tempdir().unwrap();
    let film = film(folder.path());
    (folder, film)
});

/// A server with one source that allows a single stream, and two people.
async fn house() -> House {
    described_house("http://127.0.0.1:1".into()).await
}

/// The same, with the address of a metadata service.
async fn described_house(metadata: String) -> House {
    house_of(metadata, first()).await
}

/// The same, with this source.
async fn house_of(metadata: String, provider: Provider) -> House {
    let connections = Connections::allowing(1);
    let film = provider.film.clone().unwrap_or_else(|| FILM.1.clone());
    let provider = Provider { film: Some(film), connections: connections.clone(), ..provider };
    let mut store = Store::temporary(Rules::default()).unwrap();
    store
        .save_source(
            None,
            None,
            &NewSource {
                name: "first".into(),
                url: start(provider).await,
                username: USERNAME.into(),
                password: PASSWORD.into(),
                market: None,
                streams: 1,
                accounts: None,
            },
        )
        .unwrap();
    let store = Catalogue::new(store).unwrap();
    let app = App::new(store.clone(), &metadata).await.unwrap();
    app.refresher().refresh(1).await;
    assert_eq!(store.read().sources(None).unwrap()[0].error, None);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router(app, None)).await });
    let admin = enter(&address, "Admin", SECRET).await;
    add_account(&address, &admin, "Family", true).await;
    let http = enter(&address, "Family", SECRET).await;
    for (name, original) in [("Ana", false), ("Bo", true)] {
        let mut person = person(name);
        person["original"] = original.into();
        add_person(&address, &http, person).await;
    }
    House { address, http, admin, connections, store }
}

impl House {
    fn id(&self, name: &str) -> String {
        let store = self.store.read();
        store.search(Search { text: name, limit: 1, ..Default::default() }).unwrap()[0].id.clone()
    }

    async fn play(&self, mut request: Value) -> Result<Playing, Refused> {
        // Each person has one player, unless said otherwise.
        request["player"] = request.get("player").cloned().unwrap_or(request["profile"].to_string().into());
        request["codecs"] = request.get("codecs").cloned().unwrap_or(json!(["h264"]));
        let answer = self.http.post(format!("{}/api/play", self.address)).json(&request).send().await.unwrap();
        let ok = answer.status().is_success();
        let body: Value = answer.json().await.unwrap();
        if ok { Ok(Playing(body)) } else { Err(Refused(body)) }
    }

    async fn text(&self, path: &str) -> String {
        self.http
            .get(format!("{}{path}", self.address))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .text()
            .await
            .unwrap()
    }

    /// Makes what is playing go wrong, and returns its version.
    fn fail(&self, playing: &Playing, fault: Fault) -> i64 {
        let version = playing.0["version"].as_i64().unwrap();
        let origin = self.store.read().origin(version).unwrap().unwrap();
        let past = origin.kind == Kind::Live && !playing.0["at"].is_null();
        let kind = if past { "timeshift" } else { origin.kind.as_str() };
        self.connections.fail(&format!("{kind}/{}", origin.remote_id), fault);
        version
    }

    /// Asks for the playlist as a player does, until there is no more. Returns
    /// the last one.
    async fn watch_until_it_fails(&self, playing: &Playing) -> String {
        let address = format!("{}{}", self.address, playing.0["address"].as_str().unwrap());
        let mut list = String::new();
        for _ in 0..80 {
            let answer = self.http.get(&address).send().await.unwrap();
            if answer.status() == 404 {
                return list;
            }
            list = answer.text().await.unwrap();
            assert!(!list.contains("ENDLIST"), "it must not look like the end");
            if let Some(last) = list.lines().rfind(|l| l.ends_with(".m4s") && l.starts_with("part-")) {
                self.http.get(address.replace("index.m3u8", last)).send().await.unwrap();
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        panic!("the player was never told");
    }

    async fn stop(&self, playing: &Playing) {
        let id = playing.0["id"].as_str().unwrap();
        self.http.post(format!("{}/api/stop/{id}", self.address)).send().await.unwrap();
    }
}

/// What came over the network, so that the tests see what an app sees.
#[derive(Debug)]
struct Playing(Value);

impl Playing {
    /// What is shown first.
    fn moment(&self) -> f64 {
        self.0["at"].as_f64().unwrap() + self.0["from"].as_f64().unwrap()
    }
}
#[derive(Debug)]
struct Refused(Value);

/// The picture of the test film can start every two seconds.
fn starts_just_before(at: &Value, asked: f64) {
    let gap = asked - at.as_f64().unwrap();
    assert!((-0.1..2.1).contains(&gap), "{at} instead of {asked}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_film_plays_with_the_right_sound_and_subtitles() {
    let house = house().await;
    let film = house.id("metropolis");
    let french = house.play(json!({"profile": 1, "title": film})).await.unwrap().0;
    let language = |p: &Value, of: &str, index: &str| {
        p[of]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["index"] == p[index])
            .map(|t| t["language"].as_str().unwrap().to_owned())
    };
    assert_eq!(french["duration"], 120);
    assert_eq!(language(&french, "audio", "audio_playing").as_deref(), Some("fr"));
    let playing = |p: &Value, of: &str, index: &str| {
        p[of].as_array().unwrap().iter().find(|t| t["index"] == p[index]).cloned().unwrap_or_default()
    };
    // The sound of the person's country, although another one comes first, and
    // only the subtitles that go with it.
    assert_eq!(playing(&french, "audio", "audio_playing")["market"], "fr");
    assert_eq!(playing(&french, "subtitles", "subtitles_suggested")["purpose"], "forced");
    assert_eq!(french["audio"][0]["market"], "ca");
    assert_eq!(french["subtitles"][2]["purpose"], "hearing");
    let playlist = house.text(french["address"].as_str().unwrap()).await;
    assert!(playlist.starts_with("#EXTM3U") && playlist.contains("part-0.m4s"), "{playlist}");

    // The other person likes the original sound with subtitles.
    let original = house.play(json!({"profile": 2, "title": film, "at": 61, "player": "1"})).await.unwrap().0;
    assert_eq!(language(&original, "audio", "audio_playing").as_deref(), Some("en"));
    assert_eq!(language(&original, "subtitles", "subtitles_suggested").as_deref(), Some("fr"));
    assert_eq!(playing(&original, "subtitles", "subtitles_suggested")["purpose"], "everything");
    let subtitles = original["address"]
        .as_str()
        .unwrap()
        .replace("index.m3u8", &format!("subtitles-{}.vtt", original["subtitles_suggested"]));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        house.text(original["address"].as_str().unwrap()).await.contains("part-3.m4s"),
        "it stays ahead of the viewer"
    );
    let text = house.text(&subtitles).await;
    starts_just_before(&original["at"], 61.0);
    let mut lines = text.lines().skip_while(|l| !l.contains("-->"));
    let (time, words) = (lines.next().unwrap(), lines.next().unwrap());
    let second: u32 = words.strip_prefix("seconde ").unwrap().parse().unwrap();
    let shown = format!("{:02}:{:02}.0", second / 60, second % 60);
    assert!(time.starts_with(&shown), "subtitles have the time of the film: {time} {words}");

    // Players that show subtitles by themselves find the same ones in the stream.
    let stream = |file: &str| original["address"].as_str().unwrap().replace("index.m3u8", file);
    let suggested = &original["subtitles_suggested"];
    let everything = house.text(&stream("main.m3u8")).await;
    let named = format!("NAME=\"{suggested}\",LANGUAGE=\"fr\"");
    assert!(everything.contains(&named) && everything.ends_with("index.m3u8\n"), "{everything}");
    let list = house.text(&stream(&format!("subtitles-{suggested}.m3u8"))).await;
    let part = list.lines().find(|l| l.ends_with(".vtt")).unwrap();
    let part = house.text(&stream(part)).await;
    assert!(part.starts_with("WEBVTT") && part.contains(words), "{part}");
    assert_eq!(house.connections.counts().refused, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn one_stream_is_never_exceeded() {
    let house = house().await;
    let (channel, other) = (house.id("chaine une"), house.id("ring events"));
    let first = house.play(json!({"profile": 1, "title": channel})).await.unwrap();
    // The same channel is shared; another one has to wait.
    let second = house.play(json!({"profile": 2, "title": channel})).await.unwrap();
    assert_eq!(house.connections.counts().open, 1);
    let refused = house.play(json!({"profile": 2, "title": other})).await.unwrap_err().0;
    assert_eq!((&refused["reason"], &refused["watching"]), (&json!("busy"), &json!(["Ana"])));
    // Bo has left the first channel by asking for another, and Ana still has it.
    house.text(first.0["address"].as_str().unwrap()).await;
    assert_ne!(first.0["id"], second.0["id"]);
    // Changing channel on the same screen is possible once it is alone.
    let next = house.play(json!({"profile": 1, "title": other})).await.unwrap();
    assert_eq!(house.connections.counts().open, 1);
    house.stop(&next).await;
    let counts = house.connections.counts();
    assert_eq!((counts.open, counts.refused), (0, 0));
    let gone =
        house.http.get(format!("{}{}", house.address, next.0["address"].as_str().unwrap())).send().await.unwrap();
    assert_eq!(gone.status(), 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_impatient_person_gets_the_last_thing_asked_for() {
    let house = house().await;
    let titles = [house.id("chaine une"), house.id("ring events"), house.id("metropolis"), house.id("stade live 4")];
    let press = async |i: usize| {
        tokio::time::sleep(Duration::from_millis(120 * i as u64)).await;
        house.play(json!({"profile": 1, "title": titles[i]})).await
    };
    let (a, b, c, last) = tokio::join!(press(0), press(1), press(2), press(3));
    for earlier in [a, b, c] {
        assert_eq!(earlier.unwrap_err().0["reason"], "replaced");
    }
    house.text(last.unwrap().0["address"].as_str().unwrap()).await;
    let counts = house.connections.counts();
    assert_eq!((counts.open, counts.refused), (1, 0));
}

/// Each connection to a real source takes most of a second.
#[tokio::test(flavor = "multi_thread")]
async fn jumping_in_a_film_asks_the_source_only_once() {
    let house = house().await;
    let film = house.id("metropolis");
    house.play(json!({"profile": 1, "title": film})).await.unwrap();
    // The picture is there before the rest of the film is asked for.
    let mut before = house.connections.counts().total;
    loop {
        tokio::time::sleep(Duration::from_millis(700)).await;
        let counts = house.connections.counts();
        if counts.open == 0 && counts.total == before {
            break;
        }
        before = counts.total;
    }
    let there = house.play(json!({"profile": 1, "title": film, "at": 60})).await.unwrap().0;
    starts_just_before(&there["at"], 60.0);
    house.text(there["address"].as_str().unwrap()).await;
    let counts = house.connections.counts();
    assert!(counts.total - before <= 1, "{} connections", counts.total - before);
    assert_eq!(counts.refused, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failure_is_explained_and_frees_the_stream() {
    let house = house().await;
    let film = house.id("metropolis");
    let refused = house.play(json!({"profile": 1, "title": film, "codecs": ["av1"]})).await.unwrap_err().0;
    assert_eq!(refused["reason"], "unsupported");
    assert_eq!(house.connections.counts().open, 0);
    assert!(house.play(json!({"profile": 1, "title": film})).await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn series_continue_with_the_next_episode() {
    let house = house().await;
    let series = house.id("vampires");
    // From a bookmark, before the page of the series was ever opened.
    let first = house.play(json!({"profile": 1, "title": series, "season": 1, "number": 1})).await.unwrap();
    house.stop(&first).await;
    let episodes: Value =
        serde_json::from_str(&house.text(&format!("/api/episodes?profile=1&id={series}")).await).unwrap();
    let seen: Vec<_> = episodes["episodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["season"].as_i64(), e["number"].as_i64(), e["name"].as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (Some(1), Some(1), Some("Partie 1")),
            (Some(1), Some(2), Some("Partie 2")),
            (Some(2), Some(1), Some("Partie 1"))
        ]
    );
    let playing = house.play(json!({"profile": 1, "title": series, "season": 1, "number": 2})).await.unwrap().0;
    let version = playing["version"].as_i64().unwrap();

    let resume = async |position| {
        let (series, watch) = (series.clone(), Watch { season: 1, number: 2, position, duration: 120 });
        house.store.write(move |store| store.save_watch(1, &series, version, watch, None)).await.unwrap();
        house
            .store
            .read()
            .resume(1)
            .unwrap()
            .iter()
            .map(|r| (r.watch.season, r.watch.number, r.watch.position))
            .collect::<Vec<_>>()
    };
    assert_eq!(resume(60).await, [(1, 2, 60)]);
    assert_eq!(resume(118).await, [(2, 1, 0)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_guide_says_what_is_on() {
    let house = house().await;
    let channels = house.store.read().channels(1, "fr", false).unwrap();
    let one = channels.iter().find(|c| c.title.name == "CHAÎNE UNE").unwrap();
    let now = one.now.as_ref().unwrap();
    assert_eq!(
        (now.title.as_str(), now.description.as_deref()),
        ("Émission 2 & compagnie", Some("Une émission d'essai."))
    );
    assert_eq!(one.next.as_ref().unwrap().start, now.stop);
}

/// The first version plays another film than its name says: seen by its length.
#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_is_another_film_is_left_for_later() {
    let house = described_house(fake_provider::metadata::start(Default::default()).await).await;
    let token = json!({"token": fake_provider::metadata::TOKEN, "language": "fr"});
    let answer = house.admin.put(format!("{}/api/metadata", house.address)).json(&token).send().await.unwrap();
    assert_eq!(answer.status(), 204);
    let film = house.id("nosferatu");
    house.text(&format!("/api/title?profile=1&id={film}")).await;
    let doubts = || -> Vec<_> {
        let versions = house.store.read().versions(&film).unwrap();
        versions.iter().map(|v| (v.id, v.doubt)).collect()
    };
    let before = doubts();
    assert!(before.len() == 2 && before.iter().all(|(_, d)| d.is_none()));

    // Both last two minutes instead of 95: the first one tried plays anyway.
    let playing = house.play(json!({"profile": 1, "title": film})).await.unwrap().0;
    assert_eq!(playing["duration"], 120);
    assert!(doubts().iter().all(|(_, d)| *d == Some(Doubt::OtherLength)));
    assert_eq!(house.connections.counts().refused, 0);
    // This is remembered when everything is matched again.
    house.store.write(|store| store.match_again()).await.unwrap();
    assert!(doubts().iter().all(|(_, d)| *d == Some(Doubt::OtherLength)));

    // A film of the right length is not doubted.
    let film = house.id("metropolis");
    house.text(&format!("/api/title?profile=1&id={film}")).await;
    let playing = house.play(json!({"profile": 1, "title": film})).await.unwrap().0;
    let versions = house.store.read().versions(&film).unwrap();
    assert_eq!(versions.iter().find(|v| v.id == playing["version"]).unwrap().doubt, None);

    // It was made in French: that is the original sound, although there is an
    // English one.
    let original = house.play(json!({"profile": 2, "title": film, "player": "1"})).await.unwrap().0;
    let heard = original["audio"].as_array().unwrap().iter().find(|t| t["index"] == original["audio_playing"]).unwrap();
    assert_eq!(heard["language"], "fr");
}

/// Watches a channel until it fails, then plays it again.
async fn switches_after(fault: Fault, within: u64) {
    let house = house().await;
    let ask = json!({"profile": 1, "title": house.id("chaine une")});
    let playing = house.play(ask.clone()).await.unwrap();
    let version = house.fail(&playing, fault);
    let began = std::time::Instant::now();
    house.watch_until_it_fails(&playing).await;
    assert!(began.elapsed() < Duration::from_secs(within), "{:?}", began.elapsed());
    // The only stream is free for the next version, also for someone else.
    let other = house.play(json!({"profile": 2, "title": ask["title"]})).await.unwrap();
    let playing = house.play(ask).await.unwrap();
    assert_ne!(playing.0["version"], version);
    assert_eq!(playing.0["version"], other.0["version"]);
    let counts = house.connections.counts();
    assert_eq!((counts.open, counts.refused), (1, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_that_breaks_continues_with_another_version() {
    switches_after(Fault::Gone, 5).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_that_goes_silent_continues_with_another_version() {
    switches_after(Fault::Silent, 9).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn when_every_version_fails_the_person_is_told_soon() {
    let house = house().await;
    let channel = house.id("chaine une");
    for number in 1..=9 {
        house.connections.fail(&format!("live/{number}"), Fault::Gone);
    }
    let began = std::time::Instant::now();
    let refused = house.play(json!({"profile": 1, "title": channel})).await.unwrap_err().0;
    assert_eq!(refused["reason"], "unreachable");
    assert!(began.elapsed() < Duration::from_secs(16), "{:?}", began.elapsed());
    assert_eq!(house.connections.counts().open, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_film_that_breaks_off_continues_with_another_version() {
    let house = house().await;
    let film = house.id("voyage dans la lune");
    let first = house.play(json!({"profile": 1, "title": film})).await.unwrap();
    let version = house.fail(&first, Fault::Half);
    house.stop(&first).await;

    // Asked for by name, so that it is tried although it is known to fail.
    let broken = house.play(json!({"profile": 1, "title": film, "version": version, "at": 10})).await.unwrap();
    let list = house.watch_until_it_fails(&broken).await;
    assert!(list.contains("part-5.m4s"), "what was received can be watched: {list}");

    let ask = json!({"profile": 1, "title": film, "version": version, "avoid": [version], "at": 55});
    let next = house.play(ask).await.unwrap();
    assert_ne!(next.0["version"], version);
    starts_just_before(&next.0["at"], 55.0);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let list = house.text(next.0["address"].as_str().unwrap()).await;
    assert!(list.contains("ENDLIST"), "the end of a whole film is told");
    assert_eq!(house.connections.counts().refused, 0);
}

fn now() -> i64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() as i64
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_can_be_watched_from_a_past_moment() {
    let house = house().await;
    let channel = house.id("chaine une");
    let schedule = house.text(&format!("/api/schedule?profile=1&id={channel}")).await;
    let schedule: Value = serde_json::from_str(&schedule).unwrap();
    let programmes = schedule["programmes"].as_array().unwrap();
    // The guide only knows two hours; the source remembers the week.
    let old = programmes.iter().find(|p| p["title"] == "Émission passée 100").unwrap();
    assert_eq!(schedule["replay_days"], 7);

    // Sources only count in minutes, people do not.
    let minute = old["start"].as_i64().unwrap() / 60 * 60;
    for moment in [minute, minute + 1830] {
        let playing = house.play(json!({"profile": 1, "title": channel, "at": moment})).await.unwrap();
        assert_near(playing.moment(), moment as f64);
        let asked = *house.connections.replays().last().unwrap();
        // The minute before, if a whole picture may only be there.
        assert_eq!(asked, ((moment - 12) / 60 * 60, 180), "on the clock of the source");
    }
    assert_eq!(house.connections.counts().refused, 0);

    for impossible in [now() - 40 * 24 * 3600, now() + 600] {
        let ask = json!({"profile": 1, "title": channel, "at": impossible});
        assert_eq!(house.play(ask).await.unwrap_err().0["reason"], "no-replay");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_past_moment_is_told_by_the_clock_of_the_channel() {
    let hour = now() / 60 * 60 - 3600;
    let clock = Broadcast { zero: hour - 5000, delay: 90, hole: (hour, hour + 240) };
    let house = house_of(String::new(), Provider { clock: Some(clock), ..first() }).await;
    let channel = house.id("chaine une");
    let ask = |at: Option<i64>, delay: Option<f64>| json!({"profile": 1, "title": channel, "quality": "fhd", "at": at, "delay": delay});

    let live = house.play(ask(None, None)).await.unwrap();
    assert!(live.0["at"].is_null() && live.0["delay"].is_null(), "nothing is known yet");
    // Ten seconds back from what is shown, and not from the present.
    let moment = now();
    let playing = house.play(ask(Some(moment - 10), Some(0.0))).await.unwrap();
    // So close to the present, it can start a little early.
    let at = playing.moment();
    assert!((moment as f64 - 145.0..moment as f64 - 98.0).contains(&at), "{at} at {moment}");
    assert_delay(&playing);
    let replays = house.connections.replays().len();
    let playing = house.play(ask(Some(moment - 400), playing.0["delay"].as_f64())).await.unwrap();
    assert_near(playing.moment(), moment as f64 - 400.0);
    assert_eq!(house.connections.replays().len(), replays + 1, "now it is known");

    // The source says nothing about its hole.
    let playing = house.play(ask(Some(hour + 65), None)).await.unwrap();
    assert_near(playing.moment(), hour as f64 + 240.0);
    // Who goes back is not brought to the same place again.
    let mut back = ask(Some(hour + 230), None);
    back["before"] = json!(hour + 240);
    let playing = house.play(back).await.unwrap();
    assert_near(playing.moment(), hour as f64 - 240.0);
    let playing = house.play(ask(Some(hour + 300), None)).await.unwrap();
    assert_near(playing.moment(), hour as f64 + 300.0);
    let live = house.play(ask(None, None)).await.unwrap();
    assert_delay(&live);
    assert_eq!(house.connections.counts().refused, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn programmes_are_found_by_name() {
    let house = house().await;
    let search = async |words: &str| -> Vec<Value> {
        let found = house.text(&format!("/api/search/programmes?profile=1&q={words}")).await;
        serde_json::from_str(&found).unwrap()
    };
    let titles = |found: &[Value]| -> Vec<String> {
        found.iter().map(|s| s["programme"]["title"].as_str().unwrap().to_owned()).collect()
    };
    // The guide starts two hours ago, an hour each: on now, then what comes.
    let found = search("emission").await;
    assert_eq!(titles(&found)[..3], ["Émission 2 & compagnie", "Émission 3 & compagnie", "Émission 4 & compagnie"]);
    assert_eq!(titles(&search("compagnie%2021").await), ["Émission 21 & compagnie"]);
    assert!(search("personne").await.is_empty() && search("").await.is_empty());

    // The past can be found once it is known, where it was kept.
    assert!(search("passee%20100").await.is_empty());
    house.text(&format!("/api/schedule?profile=1&id={}", house.id("chaine une"))).await;
    let past = search("passee%20100").await;
    assert_eq!(titles(&past), ["Émission passée 100"]);
    assert_eq!(past[0]["replay_days"], 7);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_that_was_not_kept_still_plays_live() {
    let house = house().await;
    let channel = house.id("chaine une");
    let best = house.play(json!({"profile": 1, "title": channel})).await.unwrap().0;
    let ask = |quality: &str| json!({"profile": 1, "title": channel, "at": now() - 3600, "quality": quality});
    for quality in ["fhd", "hd"] {
        let kept = house.play(ask(quality)).await.unwrap();
        assert_eq!(kept.0["quality"], quality);
        house.fail(&kept, Fault::Gone);
        house.stop(&kept).await;
    }
    assert_eq!(house.play(ask("fhd")).await.unwrap_err().0["reason"], "no-replay");
    let live = house.play(json!({"profile": 1, "title": channel})).await.unwrap().0;
    assert_eq!(live["version"], best["version"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_can_change_its_tracks() {
    let house = house().await;
    let ask = json!({"profile": 1, "title": house.id("chaine une"), "quality": "fhd"});
    let playing = house.play(ask.clone()).await.unwrap();
    assert_eq!(playing.0["audio"].as_array().unwrap().len(), 1);
    house.fail(&playing, Fault::Mute);
    house.stop(&playing).await;
    let again = house.play(ask).await.unwrap();
    assert_eq!(again.0["version"], playing.0["version"]);
    assert!(again.0["audio"].as_array().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_with_few_whole_pictures_starts_with_one() {
    let folder = tempfile::tempdir().unwrap();
    let film = folder.path().join("few.mkv");
    let mut make = tokio::process::Command::new("ffmpeg");
    make.args(["-v", "error", "-i"]).arg(&FILM.1).args(["-map", "0:v", "-map", "0:a:0", "-c:a", "copy"]);
    make.args(["-c:v", "libx264", "-preset", "ultrafast", "-g", "250", "-sc_threshold", "0"]).arg(&film);
    assert!(make.status().await.unwrap().success());
    let house = house_of(String::new(), Provider { film: Some(film), ..first() }).await;
    let start = now() / 60 * 60 - 3600;
    let mut playing = Playing(Value::Null);
    let mut before = Vec::new();
    // Whole pictures are ten seconds apart: one of these moments is far from one.
    for moment in [start, start + 5] {
        let ask = json!({"profile": 1, "title": house.id("chaine une"), "quality": "fhd", "at": moment});
        playing = house.play(ask).await.unwrap();
        // It starts from the one before, which the player does not show.
        assert_near(playing.moment(), moment as f64);
        before.push(playing.0["from"].as_f64().unwrap());
    }
    assert!(before.iter().any(|from| *from > 4.0), "{before:?}");
    let list = house.text(playing.0["address"].as_str().unwrap()).await;
    let part = list.lines().find(|l| l.ends_with(".m4s")).unwrap();
    let folder = playing.0["address"].as_str().unwrap().rsplit_once('/').unwrap().0;
    let init = house.http.get(format!("{}{folder}/init.mp4", house.address)).send().await.unwrap().bytes().await;
    let part = house.http.get(format!("{}{folder}/{part}", house.address)).send().await.unwrap().bytes().await;
    let file = file_of(&[init.unwrap(), part.unwrap()].concat());
    let starts = async |track: &str| -> f64 {
        let mut probe = tokio::process::Command::new("ffprobe");
        probe.args(["-v", "error", "-select_streams", track, "-show_entries", "packet=pts_time", "-of", "csv=p=0"]);
        let said = probe.arg(file.path()).output().await.unwrap().stdout;
        String::from_utf8(said).unwrap().lines().next().unwrap().trim_end_matches(',').parse().unwrap()
    };
    let (picture, sound) = (starts("v").await, starts("a").await);
    assert!((picture - sound).abs() < 1.0, "together: {picture} and {sound}");
    assert_eq!(house.connections.counts().refused, 0);
}

fn file_of(content: &[u8]) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), content).unwrap();
    file
}

/// Without an index, a file is cut at the next picture that can start.
#[track_caller]
/// The pretend source only counts in whole seconds.
fn assert_delay(playing: &Playing) {
    let delay = playing.0["delay"].as_f64().unwrap();
    assert!((89.0..92.1).contains(&delay), "{delay} instead of 90");
}

fn assert_near(at: f64, asked: f64) {
    let gap = at - asked;
    assert!((-0.2..2.1).contains(&gap), "{at} instead of {asked}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_watched_a_little_late_goes_on() {
    let house = house().await;
    let channel = house.id("chaine une");
    let playing = house.play(json!({"profile": 1, "title": channel, "at": now() - 45})).await.unwrap();
    let length = async || {
        let list = house.text(playing.0["address"].as_str().unwrap()).await;
        assert!(!list.contains("ENDLIST"), "there is more to come");
        let seconds = list.lines().filter_map(|l| l.strip_prefix("#EXTINF:")?.strip_suffix(',')?.parse::<f64>().ok());
        seconds.sum::<f64>()
    };
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (before, since) = (length().await, std::time::Instant::now());
    let started = house.connections.replays().len();
    assert!(playing.0["at"].as_f64().unwrap() + before < now() as f64 + 2.0, "nothing comes before it happens");
    tokio::time::sleep(Duration::from_secs(14)).await;
    let (more, passed) = (length().await - before, since.elapsed().as_secs_f64());
    assert!((passed - 9.0..passed + 9.0).contains(&more), "{more} s more after {passed} s");
    assert_eq!(house.connections.replays().len(), started, "it is the same recording, and not another one");
    assert_eq!(house.connections.counts().refused, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_channel_that_shows_something_else_has_another_version() {
    let twins = vec![
        ("FR| CHAINE UNE FHD", "une.fr", 7),
        ("FR| CHAINE UNE HD", "une.fr", 7),
        ("FR| CHAINE UNE FHD", "une.fr", 7),
    ];
    let house = house_of("http://127.0.0.1:1".into(), Provider { live: twins, ..first() }).await;
    for at in [None, Some(now() - 3600)] {
        let ask = |avoid: &[i64]| json!({"profile": 1, "title": house.id("chaine une"), "at": at, "avoid": avoid});
        let usual = house.play(ask(&[])).await.unwrap().0;
        let version = usual["version"].as_i64().unwrap();
        let alike: Vec<i64> = serde_json::from_value(usual["versions"].clone()).unwrap();
        assert_eq!((alike.len(), alike[0]), (2, version), "not the one of another quality");
        let other = house.play(ask(&[version])).await.unwrap().0;
        assert_eq!((&other["version"], &other["quality"]), (&json!(alike[1]), &json!("fhd")));
        assert_eq!(other["versions"], usual["versions"], "the way back");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_can_choose_the_quality() {
    let house = house().await;
    let film = house.id("voyage dans la lune");
    let channel = house.id("chaine une");
    let best = house.play(json!({"profile": 1, "title": channel})).await.unwrap().0;
    assert_eq!((&best["quality"], &best["qualities"]), (&json!("uhd"), &json!(["uhd", "fhd", "hd"])));
    let less = house.play(json!({"profile": 1, "title": channel, "quality": "hd"})).await.unwrap().0;
    assert_eq!((&less["quality"], &less["qualities"]), (&json!("hd"), &json!(["uhd", "fhd", "hd"])));
    assert_ne!(less["version"], best["version"]);

    // Like the version that was chosen by name, and only what is there.
    let film = json!({"profile": 1, "title": film, "quality": "hd"});
    assert!(house.play(film).await.is_ok(), "a quality that does not exist is no reason to refuse");
}

/// A few seconds in English, as wide as this, with these French subtitles.
fn short_film(folder: &std::path::Path, width: u32, subtitles: &str) -> PathBuf {
    let film = folder.join(format!("{width}.mkv"));
    let lines = folder.join("lines.srt");
    std::fs::write(&lines, "1\n00:00:01,000 --> 00:00:09,000\nBonjour\n\n").unwrap();
    let picture = format!("color=size={width}x{}:rate=5:duration=12", width * 9 / 16);
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", &picture, "-f", "lavfi", "-i", "sine=duration=12", "-i"])
        .arg(lines)
        .args(["-map", "0", "-map", "1", "-map", "2", "-c:v", "libx264", "-preset", "ultrafast", "-g", "10"])
        .args(["-pix_fmt", "yuv420p", "-c:a", "aac", "-c:s", "srt", "-metadata:s:a:0", "language=eng"])
        .args(["-metadata:s:s:0", "language=fre", "-metadata:s:s:0", &format!("title={subtitles}")])
        .arg(&film)
        .status();
    assert!(made.unwrap().success());
    film
}

#[tokio::test(flavor = "multi_thread")]
async fn a_person_is_told_which_quality_has_the_subtitles() {
    let folder = tempfile::tempdir().unwrap();
    let others = vec![
        ("movie/1", short_film(folder.path(), 1920, "SDH")),
        ("movie/2", short_film(folder.path(), 3840, "European")),
    ];
    let house = house_of("http://127.0.0.1:1".into(), Provider { others, ..first() }).await;
    let film = json!({"profile": 2, "title": house.id("voyage dans la lune"), "screen": "fhd"});
    let phone = house.play(film.clone()).await.unwrap().0;
    assert_eq!(phone["subtitles"][0]["purpose"], "hearing");
    assert_eq!(phone["subtitles_in"], "uhd");
    let opened = house.connections.counts().total;

    let mut choice = film.clone();
    choice["quality"] = phone["subtitles_in"].clone();
    let other = house.play(choice).await.unwrap().0;
    assert_eq!((&other["quality"], &other["subtitles"][0]["purpose"]), (&json!("uhd"), &json!("everything")));
    assert_eq!(other["subtitles_in"], Value::Null, "it has them itself");

    let again = house.play(film).await.unwrap().0;
    assert_eq!(again["subtitles_in"], "uhd");
    let counts = house.connections.counts();
    assert!(counts.total <= opened + 4, "the other one is opened once: {counts:?} after {opened}");
    assert_eq!(counts.refused, 0, "one connection at a time");
}
