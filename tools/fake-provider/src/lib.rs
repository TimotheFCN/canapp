//! Two pretend Xtream sources that overlap and disagree, with the flaws seen in
//! real ones. Every channel is invented and every film is in the public domain.

pub mod metadata;

use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt};

#[derive(Clone, Default)]
pub struct Provider {
    pub movie_categories: Vec<(u32, &'static str)>,
    /// Name, category, TMDB ID.
    pub movies: Vec<(&'static str, u32, Option<u32>)>,
    pub series: Vec<(&'static str, Option<u32>)>,
    /// Name, guide ID, days of catch-up.
    pub live: Vec<(&'static str, &'static str, u32)>,
    /// An action that answers with half a document.
    pub broken: Option<&'static str>,
    /// How long it thinks before it says something about one title.
    pub slowness: Duration,
    /// What it plays, whatever is asked: see `film`.
    pub film: Option<PathBuf>,
    /// What it plays instead for some of them, such as "movie/1".
    pub others: Vec<(&'static str, PathBuf)>,
    /// Without one, each stream counts from zero.
    pub clock: Option<Broadcast>,
    pub connections: Connections,
}

/// The clock of the channels, the same live and in what is kept. Times are Unix
/// seconds.
#[derive(Clone, Copy)]
pub struct Broadcast {
    pub zero: i64,
    /// Live comes so many seconds later than the same picture is kept.
    pub delay: i64,
    /// Nothing was kept from here to there. Who asks gets what follows.
    pub hole: (i64, i64),
}

/// The streams being delivered, counted as sources do. More than `allowed`
/// are refused.
#[derive(Clone, Default)]
pub struct Connections(Arc<Mutex<Counts>>, Arc<Mutex<HashMap<String, Fault>>>, Arc<Mutex<Vec<(i64, i64)>>>);

/// What can go wrong with a stream, also while it is being watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It ends, and is refused from then on.
    Gone,
    /// It stays open but nothing comes any more.
    Silent,
    /// Only the first half of the film is there.
    Half,
    /// It has no sound any more.
    Mute,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Counts {
    pub allowed: usize,
    pub open: usize,
    pub refused: usize,
    pub total: usize,
}

struct Connection(Connections);

impl Connections {
    pub fn allowing(allowed: usize) -> Connections {
        Connections(Arc::new(Mutex::new(Counts { allowed, ..Default::default() })), Arc::default(), Arc::default())
    }

    pub fn counts(&self) -> Counts {
        *self.0.lock().unwrap()
    }

    /// `stream` is "live/1" or "movie/2", in the order of the provider's lists.
    pub fn fail(&self, stream: &str, fault: Fault) {
        self.1.lock().unwrap().insert(stream.to_owned(), fault);
    }

    /// The next time it is asked for, it is well again.
    pub fn heal(&self, stream: &str) {
        self.1.lock().unwrap().remove(stream);
    }

    /// The past programmes delivered: from when, and how many minutes.
    pub fn replays(&self) -> Vec<(i64, i64)> {
        self.2.lock().unwrap().clone()
    }

    fn fault(&self, stream: &str) -> Option<Fault> {
        self.1.lock().unwrap().get(stream).copied()
    }

    fn connect(&self) -> Option<Connection> {
        let mut counts = self.0.lock().unwrap();
        if counts.open >= counts.allowed {
            counts.refused += 1;
            return None;
        }
        counts.open += 1;
        counts.total += 1;
        Some(Connection(self.clone()))
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.0.lock().unwrap().open -= 1;
    }
}

/// Makes a two-minute test film with a clock, French (Canadian, then European)
/// and English sound in a format browsers do not play, and French subtitles that
/// tell the time: "forced", complete, and for the hard of hearing.
pub fn film(folder: &Path) -> PathBuf {
    let subtitles = folder.join("film.srt");
    let lines = (0..120)
        .map(|s| format!("{}\n00:{:02}:{:02},000 --> 00:{1:02}:{2:02},900\nseconde {s}\n\n", s + 1, s / 60, s % 60));
    std::fs::write(&subtitles, lines.collect::<String>()).expect("a writable folder");
    let film = folder.join("film.mkv");
    let made = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=25:duration=120"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=330:duration=120",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=660:duration=120",
            "-i",
        ])
        .arg(subtitles)
        .args([
            "-map",
            "0",
            "-map",
            "1",
            "-map",
            "1",
            "-map",
            "2",
            "-map",
            "3",
            "-map",
            "3",
            "-map",
            "3",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
        ])
        .args([
            "-g",
            "50",
            "-c:a",
            "ac3",
            "-c:s",
            "srt",
            "-metadata:s:a:0",
            "language=fre",
            "-metadata:s:a:0",
            "title=VFQ",
            "-metadata:s:a:1",
            "language=fre",
            "-metadata:s:a:1",
            "title=European",
            "-metadata:s:a:2",
            "language=eng",
            "-metadata:s:s",
            "language=fre",
            "-metadata:s:s:0",
            "title=European (Forced)",
            "-metadata:s:s:1",
            "title=European",
            "-metadata:s:s:2",
            "title=SDH",
        ])
        .arg(&film)
        .status()
        .expect("ffmpeg is installed");
    assert!(made.success());
    film
}

pub const USERNAME: &str = "someone";
pub const PASSWORD: &str = "not-a-secret";

/// French naming: one entry per quality, categories that mix genre and quality.
pub fn first() -> Provider {
    Provider {
        movie_categories: vec![(1, "|FR| SCIENCE-FICTION"), (2, "|FR| 4K DOLBY VISION "), (3, "|FR| V.O SOUS TITRÉS ")],
        movies: vec![
            ("FR | Le Voyage dans la Lune (1902)", 1, Some(775)),
            ("FR | Le Voyage dans la Lune (1902)", 2, Some(775)),
            ("FR | Metropolis (1927)", 1, Some(19)),
            ("FR | Metropolis (1927) (VOST)", 3, Some(19)),
            // Carries the ID of another film.
            ("FR | Metropolis (1927)", 2, Some(775)),
            ("|FR| Nosferatu le vampire (1922)", 1, Some(653)),
            ("653-Nosferatu le vampire (1922)", 1, Some(653)),
        ],
        series: vec![("FR | Les Vampires (1915)", Some(29146))],
        live: vec![
            ("▼●★ --- ||FR|| GÉNÉRAL ||FR|| --- ★●▼", "", 0),
            ("FR | CHAÎNE UNE FHD", "une.fr", 7),
            ("FR | CHAÎNE UNE HD", "une.fr", 7),
            ("FR | CHAINE UNE 4K", "une.fr", 0),
            ("FR | CHAÎNE UNE+ HD", "uneplus.fr", 0),
            ("FR | STADE LIVE 3 FHD", "stade2.fr", 0),
            ("FR | STADE LIVE 3 HD", "stade2.fr", 0),
            ("FR | STADE LIVE 4 FHD", "stade2.fr", 0),
            ("FR | RING EVENTS 1 HD (ONLY ON LIVE)", "", 0),
        ],
        ..Default::default()
    }
}

/// Another country and other habits: original titles, no prefix, fewer IDs.
pub fn second() -> Provider {
    Provider {
        movie_categories: vec![(9, "Klassiker"), (8, "UHD Filme")],
        movies: vec![
            ("Metropolis (1927) [4K HDR10+]", 8, Some(19)),
            ("Nosferatu, eine Symphonie des Grauens (1922)", 9, Some(653)),
            ("A Trip to the Moon (1902) 1080p", 9, None),
            ("The General - 1926", 9, Some(961)),
        ],
        series: vec![("Les Vampires (1915) OmU", None)],
        live: vec![
            ("DE: KANAL EINS HD", "eins.de", 3),
            ("FR | Chaîne Une HD", "chaine1", 0),
            ("AR | CHAÎNE UNE HD", "", 0),
        ],
        ..Default::default()
    }
}

fn categories(list: &[(u32, &str)]) -> Value {
    list.iter()
        .map(|(id, name)| json!({"category_id": id.to_string(), "category_name": name, "parent_id": 0}))
        .collect()
}

fn answer(p: &Provider, action: &str) -> Value {
    match action {
        "get_vod_categories" => categories(&p.movie_categories),
        "get_vod_streams" => (1u32..)
            .zip(&p.movies)
            .map(|(i, (name, category, tmdb))| {
                json!({"num": i, "name": name, "stream_id": i, "category_id": category.to_string(),
                       "stream_icon": "", "tmdb_id": tmdb.map_or(String::new(), |t| t.to_string()),
                       "container_extension": "mkv"})
            })
            .collect(),
        "get_series" => (1u32..)
            .zip(&p.series)
            .map(|(i, (name, tmdb))| json!({"name": name, "series_id": i, "category_id": null, "tmdb": tmdb}))
            .collect(),
        "get_live_streams" => (1u32..)
            .zip(&p.live)
            .map(|(i, (name, guide, days))| {
                json!({"name": name, "stream_id": i.to_string(), "epg_channel_id": guide, "category_id": "1",
                       "tv_archive": u32::from(*days > 0), "tv_archive_duration": days.to_string()})
            })
            .collect(),
        "get_vod_info" => json!({"info": {
            "plot": "Un film d'essai qui affiche l'heure.", "genre": "Science-Fiction, Aventure", "cast": "Une Personne, Une Autre",
            "director": "Quelqu'un", "duration_secs": 120, "duration": "00:02:00", "backdrop_path": [],
            "video": {"codec_name": "h264", "width": 1280, "height": 536, "color_transfer": "smpte2084"},
            "audio": {"codec_name": "ac3", "channels": 6}, "bitrate": 4200}, "movie_data": {}}),
        "get_series_info" => {
            let episode = |season: u32, n: u32| {
                json!({"id": format!("{}", season * 100 + n), "episode_num": n, "season": season,
                       "title": format!("Les Vampires - S{season:02}E{n:02} - Partie {n}"), "container_extension": "mkv",
                       "info": {"plot": format!("La partie {n}."), "duration_secs": 120,
                                "video": {"codec_name": "h264", "width": 1920}, "audio": [], "bitrate": 0}})
            };
            json!({"info": {"plot": "Une série d'essai.", "genre": "Crime"},
                   "episodes": {"1": [episode(1, 1), episode(1, 2)], "2": [episode(2, 1)]}})
        }
        _ => json!([]),
    }
}

/// Programmes of one hour on every channel, from two hours ago to tomorrow.
fn guide(p: &Provider) -> String {
    let now = std::time::UNIX_EPOCH.elapsed().expect("after 1970").as_secs() / 3600 * 3600;
    let clock = |t: u64| {
        // Days to a date, by Howard Hinnant's method.
        let z = t / 86400 + 719_468;
        let (era, day) = (z / 146_097, z % 146_097);
        let year = (day - day / 1460 + day / 36524 - day / 146_096) / 365;
        let rest = day - (365 * year + year / 4 - year / 100);
        let m = (5 * rest + 2) / 153;
        let month = if m < 10 { m + 3 } else { m - 9 };
        let y = year + era * 400 + u64::from(month <= 2);
        format!("{y:04}{month:02}{:02}{:02}{:02}00 +0000", rest - (153 * m + 2) / 5 + 1, t / 3600 % 24, t / 60 % 60)
    };
    let mut guides: Vec<&str> = p.live.iter().map(|c| c.1).filter(|g| !g.is_empty()).collect();
    guides.sort_unstable();
    guides.dedup();
    let mut xml = String::from("<?xml version=\"1.0\"?><tv>");
    for (guide, i) in guides.iter().flat_map(|g| (0..26u64).map(move |i| (g, i))) {
        let start = now - 7200 + i * 3600;
        xml += &format!(
            "<programme start=\"{}\" stop=\"{}\" channel=\"{guide}\"><title lang=\"fr\">Émission {i} &amp; compagnie</title>\
             <desc>Une émission d&#39;essai.</desc></programme>",
            clock(start),
            clock(start + 3600)
        );
    }
    xml + "</tv>"
}

/// Far from here, and not by whole hours.
const ZONE: &str = "Asia/Kathmandu";

/// The film as a channel, in bytes.
const RECORDED_PER_SECOND: u64 = 252_800;

fn asked_byte(headers: &HeaderMap) -> Option<u64> {
    headers.get(header::RANGE)?.to_str().ok()?.strip_prefix("bytes=")?.split('-').next()?.parse().ok()
}

/// "2026-12-24:20-30", on the clock of this source.
fn asked_time(text: &str) -> Option<i64> {
    let time = jiff::civil::DateTime::strptime("%Y-%m-%d:%H-%M", text).ok()?;
    Some(time.in_tz(ZONE).ok()?.timestamp().as_second())
}

fn now() -> i64 {
    std::time::UNIX_EPOCH.elapsed().expect("after 1970").as_secs() as i64
}

/// Every hour of the past week, as sources write it.
fn past(p: &Provider, channel: &str) -> Value {
    use base64::Engine;
    let coded = |text: String| base64::prelude::BASE64_STANDARD.encode(text);
    let days = channel.parse::<usize>().ok().and_then(|n| p.live.get(n.checked_sub(1)?)).map_or(0, |c| c.2);
    let hour = now() / 3600 * 3600;
    let list = (-24 * i64::from(days)..2).map(|i| {
        json!({"title": coded(format!("Émission passée {}", -i)), "description": coded("Déjà vue.".into()),
               "start_timestamp": (hour + i * 3600).to_string(), "stop_timestamp": (hour + (i + 1) * 3600).to_string()})
    });
    json!({"epg_listings": list.collect::<Vec<_>>()})
}

/// A film can be read from anywhere; a channel is endless.
async fn stream(State(p): State<Arc<Provider>>, uri: Uri, headers: HeaderMap) -> Response {
    let Some(film) = &p.film else { return StatusCode::NOT_FOUND.into_response() };
    if !uri.path().contains(&format!("/{USERNAME}/{PASSWORD}/")) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    // "/live/<user>/<password>/1.ts"
    let place: Vec<&str> = uri.path().split(['/', '.']).filter(|p| !p.is_empty()).collect();
    let replay = place[0] == "timeshift";
    let name = format!("{}/{}", place[0], place[if replay { 5 } else { 3 }]);
    let film = p.others.iter().find(|(other, _)| *other == name).map_or(film, |(_, other)| other);
    let fault = p.connections.fault(&name);
    if fault == Some(Fault::Gone) {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let (mut left, mut skip, mut kept) = (u64::MAX, 0, None);
    let mut shown = now() - p.clock.map_or(0, |c| c.delay);
    let pace: &[&str] = if replay { &[] } else { &["-re"] };
    // Recordings are cut anywhere, and not where a whole picture is.
    let begin: &[&str] = if replay { &["-ss", "0.6", "-copyinkf"] } else { &[] };
    if replay {
        let asked = place[3].parse::<i64>().ok().zip(asked_time(place[4]));
        let Some((minutes, from)) = asked.filter(|(_, from)| *from < now()) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        // Real ones nearly stop when they are asked for the future.
        if minutes > (now() - from) / 60 + 1 {
            return StatusCode::BAD_REQUEST.into_response();
        }
        shown = match p.clock {
            Some(Broadcast { hole: (start, end), .. }) if (start..end).contains(&from) => end,
            _ => from,
        };
        // What a channel sent does not change, and more comes every second.
        let size = (minutes * 60).min(now() - from) as u64 * RECORDED_PER_SECOND;
        kept = Some(size);
        match asked_byte(&headers) {
            Some(first) if first >= size => return StatusCode::RANGE_NOT_SATISFIABLE.into_response(),
            Some(first) => skip = first,
            None => p.connections.2.lock().unwrap().push((from, minutes)),
        }
        left = size - skip;
    }
    let Some(connection) = p.connections.connect() else { return StatusCode::FORBIDDEN.into_response() };
    let channel = replay || place[0] == "live";
    let (status, fields, input): (_, HeaderMap, Box<dyn AsyncRead + Send + Unpin>) = if channel {
        let mut child = tokio::process::Command::new("ffmpeg")
            .args(["-v", "quiet"])
            .args(pace)
            .args(["-stream_loop", "-1", "-i"])
            .arg(film)
            .args(["-map", "0:v", "-c", "copy"])
            .args(if fault == Some(Fault::Mute) { &[][..] } else { &["-map", "0:a:0"] })
            .args(begin)
            .args(["-output_ts_offset", &p.clock.map_or(0, |c| shown - c.zero).to_string()])
            .args(["-f", "mpegts", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .expect("ffmpeg is installed");
        // It ends by itself when nobody reads.
        let mut sent = child.stdout.take().expect("piped");
        tokio::io::copy(&mut (&mut sent).take(skip), &mut tokio::io::sink()).await.expect("endless");
        match kept {
            Some(size) if asked_byte(&headers).is_some() => {
                let span = format!("bytes {skip}-{}/{size}", size - 1).parse().expect("ASCII");
                (StatusCode::PARTIAL_CONTENT, HeaderMap::from_iter([(header::CONTENT_RANGE, span)]), Box::new(sent))
            }
            _ => (StatusCode::OK, HeaderMap::new(), Box::new(sent)),
        }
    } else {
        let mut file = tokio::fs::File::open(film).await.expect("the film exists");
        let size = file.metadata().await.expect("readable").len();
        let range = asked_byte(&headers);
        let from: u64 = range.unwrap_or(0).min(size);
        if fault == Some(Fault::Half) {
            if from >= size / 2 {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            left = size / 2 - from;
        }
        file.seek(std::io::SeekFrom::Start(from)).await.expect("seekable");
        let fields = [
            (header::CONTENT_LENGTH, (size - from).to_string()),
            (header::ACCEPT_RANGES, "bytes".to_owned()),
            (header::CONTENT_RANGE, format!("bytes {from}-{}/{size}", size.saturating_sub(1))),
        ];
        let fields = fields.into_iter().map(|(k, v)| (k, v.parse().expect("ASCII"))).collect();
        (if range.is_some() { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK }, fields, Box::new(file))
    };
    let body = futures_util::stream::unfold((input, connection, left, name), |state| async move {
        let (mut input, connection, left, name) = state;
        match connection.0.fault(&name) {
            Some(Fault::Gone) => return None,
            Some(Fault::Silent) => std::future::pending().await,
            _ => {}
        }
        let mut part = vec![0; left.min(32 * 1024) as usize];
        match input.read(&mut part).await {
            Ok(n) if n > 0 => {
                part.truncate(n);
                Some((Ok::<_, std::io::Error>(part), (input, connection, left - n as u64, name)))
            }
            _ => None,
        }
    });
    (status, fields, Body::from_stream(body)).into_response()
}

async fn player_api(State(p): State<Arc<Provider>>, Query(q): Query<HashMap<String, String>>) -> Response {
    let field = |name: &str| q.get(name).map(String::as_str).unwrap_or("");
    if (field("username"), field("password")) != (USERNAME, PASSWORD) {
        return Json(json!({"user_info": {"auth": 0}})).into_response();
    }
    let action = field("action");
    if action.ends_with("_info") {
        tokio::time::sleep(p.slowness).await;
    }
    let body = match action {
        "" => json!({"user_info": {"auth": 1}, "server_info": {"timezone": ZONE, "timestamp_now": now()}}),
        "get_simple_data_table" => past(&p, field("stream_id")),
        _ => answer(&p, action),
    };
    if p.broken == Some(action) {
        let text = body.to_string();
        return text[..text.len() / 2].to_owned().into_response();
    }
    Json(body).into_response()
}

pub fn router(provider: Provider) -> Router {
    Router::new()
        .route("/player_api.php", get(player_api))
        .route("/xmltv.php", get(async |State(p): State<Arc<Provider>>| guide(&p)))
        .fallback(stream)
        .with_state(Arc::new(provider))
}

/// Serves a source on a free local port and returns its address.
pub async fn start(provider: Provider) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free local port");
    let address = listener.local_addr().expect("a bound address");
    tokio::spawn(async move { axum::serve(listener, router(provider)).await });
    format!("http://{address}")
}
