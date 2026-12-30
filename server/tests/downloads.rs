//! Films and episodes kept on a device, from a source that allows one stream.

use canapp::api::{App, router};
use canapp::catalogue::rules::Rules;
use canapp::catalogue::{Catalogue, Shared};
use canapp::sources::NewSource;
use canapp::store::{Search, Store};
use fake_provider::{Connections, Fault, PASSWORD, Provider, USERNAME, film, first, start};
use reqwest::StatusCode;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

mod home;
use home::{SECRET, add_person, enter, person};

static FILM: LazyLock<(tempfile::TempDir, PathBuf)> = LazyLock::new(|| {
    let folder = tempfile::tempdir().unwrap();
    let film = film(folder.path());
    (folder, film)
});

struct House {
    address: String,
    http: reqwest::Client,
    connections: Connections,
    store: Shared,
}

/// One person, and a source whose films can be kept.
async fn house() -> House {
    let connections = Connections::allowing(1);
    let provider = Provider { film: Some(FILM.1.clone()), connections: connections.clone(), ..first() };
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
    let app = App::new(store.clone(), "http://127.0.0.1:1").await.unwrap();
    app.refresher().refresh(1).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router(app, None)).await });
    let http = enter(&address, "Admin", SECRET).await;
    add_person(&address, &http, person("Ana")).await;
    House { address, http, connections, store }
}

impl House {
    fn id(&self, name: &str) -> String {
        let store = self.store.read();
        store.search(Search { text: name, limit: 1, ..Default::default() }).unwrap()[0].id.clone()
    }

    async fn post(&self, path: &str, body: Value) -> Value {
        let answer = self.http.post(format!("{}{path}", self.address)).json(&body).send().await.unwrap();
        answer.json().await.unwrap()
    }

    async fn get(&self, path: &str) -> Value {
        self.http.get(format!("{}{path}", self.address)).send().await.unwrap().json().await.unwrap()
    }

    async fn versions(&self, title: &str) -> Vec<Value> {
        self.get(&format!("/api/title?profile=1&id={title}")).await["versions"].as_array().unwrap().clone()
    }

    /// Keeps its best version on the phone.
    async fn keep(&self, title: &str, of_season: Value) -> Vec<Value> {
        let mut new = json!({"profile": 1, "player": "phone", "title": title});
        new["version"] = self.versions(title).await[0]["id"].clone();
        new.as_object_mut().unwrap().extend(of_season.as_object().unwrap().clone());
        self.post("/api/downloads", new).await.as_array().unwrap().clone()
    }

    async fn kept(&self, received: &[&Value]) -> Vec<Value> {
        let body = json!({"profile": 1, "player": "phone", "received": received});
        self.post("/api/downloads/kept", body).await.as_array().unwrap().clone()
    }

    async fn until(&self, state: &str) -> Value {
        for _ in 0..200 {
            let kept = self.kept(&[]).await;
            if kept[0]["state"] == state {
                return kept[0].clone();
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("never {state}: {:?}", self.kept(&[]).await);
    }

    async fn film(&self, download: &Value, range: &[(&str, String)]) -> reqwest::Response {
        let id = download["id"].as_str().unwrap();
        let mut request = self.http.get(format!("{}/api/downloads/{id}/film.mp4", self.address));
        for (name, value) in range {
            request = request.header(*name, value);
        }
        request.send().await.unwrap()
    }

    /// The name that the source gives the file of a film.
    fn file(&self, download: &Value) -> String {
        let origin = self.store.read().origin(download["version"].as_i64().unwrap()).unwrap().unwrap();
        format!("movie/{}", origin.remote_id)
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_gets_a_film_with_all_that_can_be_heard_and_read() {
    let house = house().await;
    let download = house.keep(&house.id("metropolis"), json!({})).await.remove(0);
    // Asked for at once, as a phone does before it is put away.
    let answer = house.film(&download, &[]).await;
    assert_eq!(answer.status(), StatusCode::OK);
    let tag = answer.headers()["etag"].to_str().unwrap().to_owned();
    let film = answer.bytes().await.unwrap();
    let playing = house.get(&format!("/api/downloads/{}/playing.json", download["id"].as_str().unwrap())).await;
    assert_eq!(
        (&playing["duration"], &playing["at"], &playing["quality"]),
        (&json!(120), &json!(0.0), &download["quality"])
    );
    let chosen = |of: &str, index: &str| {
        let tracks = playing[of].as_array().unwrap();
        tracks.iter().find(|t| t["index"] == playing[index]).cloned().unwrap()
    };
    assert_eq!(chosen("audio", "audio_playing")["market"], "fr");
    assert_eq!(chosen("subtitles", "subtitles_suggested")["purpose"], "forced");

    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("film.mp4");
    std::fs::write(&file, &film).unwrap();
    let probe = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "stream=codec_name:stream_tags=language", "-of", "csv=p=0"])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(
        // Some versions of ffprobe end the line of a sound with a comma.
        String::from_utf8(probe.stdout).unwrap().lines().map(|l| l.trim_end_matches(',')).collect::<Vec<_>>(),
        ["h264,und", "ac3,fre", "ac3,fre", "ac3,eng", "mov_text,fre", "mov_text,fre", "mov_text,fre"]
    );

    // Cut off, the phone asks for the rest, unless the file changed meanwhile.
    let rest = |tag: String| [("range", "bytes=1000-".to_owned()), ("if-range", tag)];
    let same = house.film(&download, &rest(tag)).await;
    assert_eq!(same.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(same.bytes().await.unwrap(), film[1000..]);
    assert_eq!(house.film(&download, &rest("\"another\"".into())).await.status(), StatusCode::OK);

    // Once it is there, the server has no use for it.
    let kept = house.kept(&[&download["id"]]).await;
    assert_eq!(kept[0]["state"], "received");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(house.film(&download, &[]).await.status(), StatusCode::GONE);
    let counts = house.connections.counts();
    assert_eq!((counts.open, counts.total, counts.refused), (0, 1, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_gives_way_to_who_watches() {
    let house = house().await;
    let title = house.id("metropolis");
    let file = {
        let version = house.versions(&title).await.remove(0);
        house.file(&json!({"version": version["id"]}))
    };
    // It never ends by itself.
    house.connections.fail(&file, Fault::Silent);
    house.keep(&title, json!({})).await;
    house.until("fetching").await;
    let request = json!({"profile": 1, "player": "tv", "title": house.id("chaine une"), "codecs": ["h264"]});
    let playing = house.post("/api/play", request).await;
    assert!(playing["address"].is_string(), "{playing}");
    house.until("waiting").await;
    let counts = house.connections.counts();
    assert_eq!((counts.open, counts.refused), (1, 0));
    house.connections.heal(&file);
    house.http.post(format!("{}/api/stop/{}", house.address, playing["id"].as_str().unwrap())).send().await.unwrap();
    house.until("ready").await;
    assert_eq!(house.connections.counts().refused, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_goes_on_where_it_was_cut_off() {
    let house = house().await;
    let title = house.id("metropolis");
    let version = house.versions(&title).await.remove(0);
    let file = house.file(&json!({"version": version["id"]}));
    house.connections.fail(&file, Fault::Half);
    house.keep(&title, json!({})).await;
    while house.connections.counts().total == 0 || house.connections.counts().open > 0 {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let waiting = house.until("waiting").await;
    assert_eq!((waiting["share"].as_f64().unwrap() * 100.0).round(), 50.0);
    house.connections.heal(&file);
    // The person asks again, and does not have to wait for the next try.
    let again = json!({"version": waiting["version"]});
    let again = house.keep(&title, again).await.remove(0);
    assert_eq!(again["id"], waiting["id"]);
    house.until("ready").await;
    let film = house.film(&again, &[]).await.bytes().await.unwrap();
    assert!(film.len() as u64 > std::fs::metadata(&FILM.1).unwrap().len() / 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_come_in_their_order() {
    let house = house().await;
    let series = house.id("vampires");
    let asked = house.keep(&series, json!({"season": 1, "numbers": [1, 2, 9]})).await;
    let places: Vec<_> = asked.iter().map(|d| (d["season"].as_i64(), d["number"].as_i64())).collect();
    assert_eq!(places, [(Some(1), Some(1)), (Some(1), Some(2))], "the source has no ninth");
    for download in &asked {
        assert_eq!(house.film(download, &[]).await.status(), StatusCode::OK);
    }
    assert_eq!(house.connections.counts().refused, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_leave_with_their_source() {
    let house = house().await;
    let title = house.id("metropolis");
    assert!(house.versions(&title).await.iter().all(|v| v["weight"].as_u64().unwrap() > 0));
    let download = house.keep(&title, json!({})).await.remove(0);
    house.until("ready").await;
    let kept = house.kept(&[]).await;
    assert!(kept[0]["size"].as_u64().unwrap() > 0);
    assert_eq!(kept[0]["id"], download["id"]);
    house.http.delete(format!("{}/api/sources/1", house.address)).send().await.unwrap();
    assert!(house.kept(&[]).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_watched_without_the_server_counts_when_it_was() {
    let house = house().await;
    let title = house.id("metropolis");
    let download = house.keep(&title, json!({})).await.remove(0);
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let watch = async |position: u32, seen: Option<u64>| {
        let body = json!({"profile": 1, "title": title, "version": download["version"], "season": 0, "number": 0,
            "position": position, "duration": 120, "seen": seen});
        house.http.put(format!("{}/api/progress", house.address)).json(&body).send().await.unwrap();
        house.kept(&[]).await[0]["watched"]["position"].clone()
    };
    assert_eq!(watch(40, Some(now - 3600)).await, 40);
    assert_eq!(watch(60, None).await, 60);
    assert_eq!(watch(20, Some(now - 1800)).await, 60, "they went on elsewhere since");
}
