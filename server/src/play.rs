//! Playing: choosing a version, respecting the streams each source allows, and
//! giving browsers something they understand.
//!
//! The picture is never converted, only the sound, so a small computer is
//! enough.

use crate::catalogue::Shared;
use crate::entry::Kind;
use crate::refresh::Refresher;
use crate::relay::Relay;
use crate::rules::{Purpose, Quality, Rules};
use crate::sources::Origin;
use crate::store::Version;
use crate::text;
use anyhow::{Context, Result, bail};
use rand::distr::{Alphanumeric, SampleString};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;
use utoipa::ToSchema;

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct Request {
    pub profile: i64,
    pub title: String,
    /// For an episode.
    pub season: Option<u16>,
    pub number: Option<u16>,
    /// Seconds from the beginning.
    #[serde(default)]
    pub at: u32,
    /// Chosen by the person; otherwise the best one is.
    pub version: Option<i64>,
    /// An audio track of `Playing::audio`.
    pub audio: Option<usize>,
    /// What the device can show: "h264", "hevc", "av1"...
    pub codecs: Vec<String>,
    /// The highest useful quality for the screen.
    pub screen: Option<Quality>,
    /// Versions that just failed in this player. Similar ones are tried before.
    #[serde(default)]
    pub avoid: Vec<i64>,
    /// A random name the player keeps while it is open. One player plays one
    /// thing: a new request ends the previous one, even if it is still starting.
    pub player: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Track {
    /// Its number in the file.
    pub index: usize,
    /// Two letters if known, such as "fr".
    pub language: Option<String>,
    /// The market it is made for, if the file says: Canadian French is "ca".
    pub market: Option<String>,
    pub purpose: Purpose,
    /// As written in the file, often technical.
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Playing {
    /// To stop it.
    pub id: String,
    pub version: i64,
    /// Where the player finds the HLS playlist.
    pub address: String,
    /// Exactly where the playlist starts, in seconds from the beginning: a
    /// little before what was asked, where the picture can start.
    pub at: f64,
    /// Unknown for a channel.
    pub duration: Option<u32>,
    pub audio: Vec<Track>,
    pub audio_playing: Option<usize>,
    /// Each at `subtitles-<index>.vtt`, next to the playlist. Their times count
    /// from the beginning of the film, not of the playlist.
    pub subtitles: Vec<Track>,
    pub subtitles_suggested: Option<usize>,
}

/// Why nothing plays, in terms a person can act on.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(tag = "reason", rename_all = "kebab-case")]
pub enum Refusal {
    /// Every stream the sources allow is in use.
    Busy { watching: Vec<String> },
    /// The sources did not deliver.
    Unreachable,
    /// The device cannot show any version.
    Unsupported,
    /// The title comes from a file, not from a subscription.
    NotPlayable,
    /// The same player asked for something else meanwhile.
    Replaced,
}

#[derive(Debug, Clone)]
struct Media {
    video: usize,
    codec: String,
    audio: Vec<Track>,
    subtitles: Vec<Track>,
    duration: Option<u32>,
}

struct Stream {
    source: String,
    version: i64,
    live: bool,
    folder: PathBuf,
    stop: CancellationToken,
    /// The connection to the source is closed.
    closed: CancellationToken,
    media: tokio::sync::OnceCell<Option<Media>>,
    /// The source refuses to go on.
    lost: Arc<AtomicBool>,
    /// Where a film starts, in seconds from the beginning, once there is a picture.
    at: tokio::sync::OnceCell<f64>,
    /// The number of the last part a viewer asked for.
    watched: AtomicU32,
}

struct Viewer {
    stream: Arc<Stream>,
    name: String,
    player: String,
    seen: Instant,
}

enum Reserved {
    New(Arc<Stream>),
    Shared(Arc<Stream>),
    /// Someone just stopped: when their connection is closed.
    Soon(CancellationToken),
    /// Who is using every stream.
    Busy(Vec<String>),
}

#[derive(Default)]
struct State {
    viewers: HashMap<String, Viewer>,
    /// Every stream that may still have a connection to its source.
    streams: Vec<Arc<Stream>>,
    /// The latest request of each player. The numbers never go back.
    requests: HashMap<String, u64>,
    asked: u64,
    media: HashMap<(i64, String), Media>,
    /// When versions failed.
    failures: HashMap<i64, Instant>,
}

pub struct Players {
    store: Shared,
    relay: Arc<Relay>,
    folder: tempfile::TempDir,
    state: Mutex<State>,
}

/// A player asks for something at least every few seconds, even when paused.
/// Browsers slow hidden pages down to once a minute.
const GONE_AFTER: Duration = Duration::from_secs(100);
const START_WITHIN: Duration = Duration::from_secs(25);
/// The same while there are other versions to try.
const START_SOON: Duration = Duration::from_secs(12);
/// The same for a version that failed lately.
const START_AGAIN: Duration = Duration::from_secs(8);
/// Trying more versions for longer would only make the person wait.
const GIVE_UP_AFTER: Duration = Duration::from_secs(15);
const MOST_FAILURES: u32 = 3;
/// Versions that failed are tried after similar ones for this long.
const FAILURE_COUNTS: Duration = Duration::from_secs(10 * 60);
/// A channel has failed when nothing comes for so long, or for three times the
/// length of its parts. By then, the picture stands still.
const SILENT_AFTER: Duration = Duration::from_secs(6);
/// The tools otherwise study a channel for five seconds before starting.
const LOOK_BRIEFLY: [&str; 4] = ["-analyzeduration", "700000", "-probesize", "2000000"];
const SEGMENT_SECONDS: u32 = 2;
const AHEAD_SECONDS: f64 = 120.0;
/// How far back a channel can be rewound.
const REWIND_SECONDS: u32 = 30 * 60;

fn new_id() -> String {
    Alphanumeric.sample_string(&mut rand::rng(), 24)
}

/// Versions a person understands come first.
fn suits(v: &Version, market: &str, original: bool) -> impl Ord + use<> {
    (
        v.doubt.is_some(),
        v.market.as_deref().is_some_and(|m| m != market),
        // Several languages suit everyone.
        !v.multi_audio && v.subtitled != original,
    )
}

/// The best picture for this screen comes first.
fn picture(v: &Version, screen: Quality) -> impl Ord + use<> {
    let quality = v.quality.unwrap_or(Quality::Sd);
    (
        // Too large only costs bandwidth, too small is ugly.
        quality > screen,
        std::cmp::Reverse(quality.min(screen)),
        // Dolby Vision without fallback shows wrong colours in browsers.
        v.hdr.is_some(),
        std::cmp::Reverse(v.kbps),
    )
}

const PLAYLIST: &str = "index.m3u8";
/// Written by FFmpeg: when they are in the film.
const FIRST_PICTURE: &str = "first-picture.txt";
const FIRST_SOUND: &str = "first-sound.txt";
const END: &str = "#EXT-X-ENDLIST";

/// The parts in a playlist: their number, and the length the film gives them.
fn parts(list: &str) -> impl Iterator<Item = (u32, f64)> {
    let mut length = 0.0;
    list.lines().filter_map(move |line| {
        if let Some(seconds) = line.strip_prefix("#EXTINF:") {
            length = seconds.trim_end_matches(',').parse().unwrap_or(0.0);
        }
        part_number(line).map(|number| (number, length))
    })
}

impl Stream {
    /// Received but not watched yet.
    fn seconds_ahead(&self) -> f64 {
        let watched = self.watched.load(Ordering::Relaxed);
        let list = std::fs::read_to_string(self.folder.join(PLAYLIST)).unwrap_or_default();
        parts(&list).filter(|(number, _)| *number > watched).map(|(_, length)| length).sum()
    }

    /// The playlist for a player, or nothing once there is no more to watch
    /// because the stream failed.
    fn playlist(&self) -> Option<String> {
        let path = self.folder.join(PLAYLIST);
        let list = std::fs::read_to_string(&path).ok()?;
        let over = self.closed.is_cancelled() || self.lost.load(Ordering::Relaxed);
        if self.live {
            let usual = parts(&list).map(|(_, length)| length).fold(0.0, f64::max);
            let patience = SILENT_AFTER.max(Duration::from_secs_f64(usual * 3.0));
            let silent = std::fs::metadata(&path).ok()?.modified().ok()?.elapsed().is_ok_and(|t| t > patience);
            return (!over && !silent).then_some(list);
        }
        let ended = list.contains(END);
        let received = self.at.get().unwrap_or(&0.0) + parts(&list).map(|(_, length)| length).sum::<f64>();
        let whole = match self.media.get().and_then(|m| m.as_ref()?.duration) {
            // The end of the picture is not exactly that of the file.
            Some(length) => received + f64::max(20.0, f64::from(length) * 0.02) >= f64::from(length),
            None => ended,
        };
        if whole || !(ended || over) {
            return Some(list);
        }
        // The tools write an end when the source hangs up. What was received can
        // still be watched, but it must not look like the end of the film.
        let last = parts(&list).last().map_or(0, |(number, _)| number);
        (self.watched.load(Ordering::Relaxed) < last).then(|| list.replace(END, ""))
    }
}

fn part_number(name: &str) -> Option<u32> {
    name.strip_prefix("part-")?.strip_suffix(".m4s")?.parse().ok()
}

impl Players {
    pub async fn new(store: Shared) -> Result<Arc<Players>> {
        let players = Arc::new(Players {
            store,
            relay: Arc::new(Relay::start().await?),
            folder: tempfile::Builder::new().prefix("canapp-").tempdir()?,
            state: Mutex::default(),
        });
        let weak = Arc::downgrade(&players);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let Some(players) = weak.upgrade() else { break };
                players.let_go_of_silent_viewers().await;
            }
        });
        Ok(players)
    }

    async fn let_go_of_silent_viewers(&self) {
        let silent: Vec<String> = {
            let state = self.state.lock().unwrap();
            state.viewers.iter().filter(|(_, v)| v.seen.elapsed() > GONE_AFTER).map(|(id, _)| id.clone()).collect()
        };
        for id in silent {
            self.stop(&id).await;
        }
        let mut state = self.state.lock().unwrap();
        if state.viewers.is_empty() && state.streams.iter().all(|s| s.closed.is_cancelled()) {
            state.requests.clear();
        }
    }

    pub async fn play(&self, request: Request, refresher: &Refresher) -> Result<Result<Playing, Refusal>> {
        let (number, previous) = {
            let mut state = self.state.lock().unwrap();
            state.asked += 1;
            let number = state.asked;
            state.requests.insert(request.player.clone(), number);
            let viewers = state.viewers.iter().filter(|(_, v)| v.player == request.player);
            (number, viewers.map(|(id, _)| id.clone()).collect::<Vec<_>>())
        };
        for viewer in previous {
            self.stop(&viewer).await;
        }
        let replaced =
            || self.state.lock().unwrap().requests.get(&request.player).is_some_and(|latest| *latest > number);
        // The page of the series may never have been opened: a bookmark, or a
        // catalogue made again.
        let asked = if request.season.is_some() { refresher.ask_about(&request.title).await } else { Ok(()) };
        let (profile, versions, episodes) = {
            let store = self.store.read();
            let profile = store.profile(request.profile)?.context("no such profile")?;
            (profile, store.versions(&request.title)?, store.source_episodes(&request.title)?)
        };
        if let (Err(e), true) = (asked, episodes.is_empty()) {
            eprintln!("asking about the episodes of {}: {e:#}", request.title);
            return Ok(Err(Refusal::Unreachable));
        }
        let person = &profile.profile;
        let mut versions = versions;
        let screen = request.screen.unwrap_or(Quality::Uhd);
        // The person's choice counts as long as it works.
        if let Some(chosen) = request.version.filter(|v| !request.avoid.contains(v)) {
            versions.retain(|v| v.id == chosen);
        }
        let failed: HashSet<i64> = {
            let mut state = self.state.lock().unwrap();
            state.failures.retain(|_, since| since.elapsed() < FAILURE_COUNTS);
            state.failures.keys().copied().collect()
        };
        // Sources that did not deliver now.
        let mut troubled: HashSet<String> = HashSet::new();
        let began = Instant::now();

        let mut watching: Vec<String> = Vec::new();
        let (mut unsupported, mut unreachable) = (false, 0);
        // The best version that turned out to be another film.
        let mut other_film = None;
        let mut sure = versions.iter().filter(|v| v.doubt.is_none()).count();
        loop {
            let order = |v: &Version| {
                let trouble = (request.avoid.contains(&v.id), failed.contains(&v.id), troubled.contains(&v.source));
                (suits(v, &person.market, person.original), trouble, picture(v, screen))
            };
            let Some(best) = (0..versions.len()).min_by_key(|i| order(&versions[*i])) else { break };
            let version = versions.remove(best);
            sure -= usize::from(version.doubt.is_none());
            let Some(origin) = self.store.read().origin(version.id)? else { continue };
            let Some(login) = &origin.login else { continue };
            if version.video_codec.as_ref().is_some_and(|c| !request.codecs.contains(c)) {
                unsupported = true;
                continue;
            }
            let (remote_id, extension) = match (request.season, request.number) {
                (Some(season), Some(number)) => {
                    let episode =
                        episodes.iter().find(|(id, e)| *id == version.id && (e.season, e.number) == (season, number));
                    let Some((_, e)) = episode else { continue };
                    (e.remote_id.clone(), e.extension.clone())
                }
                _ => (origin.remote_id.clone(), origin.extension.clone()),
            };
            let url = login.stream(origin.kind, &remote_id, extension.as_deref())?;
            if replaced() {
                return Ok(Err(Refusal::Replaced));
            }
            let (stream, first) = loop {
                match self.reserve(&origin, version.id) {
                    Reserved::New(stream) => break (Some(stream), true),
                    Reserved::Shared(stream) => break (Some(stream), false),
                    Reserved::Soon(ending) => ending.cancelled().await,
                    Reserved::Busy(people) => {
                        watching.extend(people);
                        break (None, false);
                    }
                }
            };
            let Some(stream) = stream else { continue };
            let chosen = Chosen {
                version: version.id,
                remote_id,
                url,
                request: &request,
                language: &person.language,
                market: &person.market,
                original: person.original,
                patience: if failed.contains(&version.id) || request.avoid.contains(&version.id) {
                    START_AGAIN
                } else if versions.is_empty() {
                    START_WITHIN
                } else {
                    START_SOON
                },
            };
            match self.start(&stream, first, chosen, &person.name).await {
                Ok(Some(playing)) if replaced() => {
                    self.stop(&playing.id).await;
                    return Ok(Err(Refusal::Replaced));
                }
                Ok(Some(playing)) => {
                    let film = playing.duration.filter(|_| origin.kind == Kind::Movie);
                    let id = version.id;
                    let other = match film {
                        Some(length) => self.store.write(move |store| store.measured(id, length)).await?,
                        None => false,
                    };
                    if !other || request.version.is_some() || sure == 0 {
                        return Ok(Ok(playing));
                    }
                    self.stop(&playing.id).await;
                    other_film.get_or_insert(version.id);
                    continue;
                }
                Ok(None) => unsupported = true,
                Err(_) if replaced() => {}
                Err(e) => {
                    eprintln!("could not play from {}: {e:#}", origin.source);
                    unreachable += 1;
                    self.state.lock().unwrap().failures.insert(version.id, Instant::now());
                    troubled.insert(origin.source.clone());
                }
            }
            if first {
                self.end(&stream).await;
            }
            if unreachable == MOST_FAILURES || (unreachable > 0 && began.elapsed() > GIVE_UP_AFTER) {
                break;
            }
        }
        // Better than nothing: the length can also be a mistake of the metadata.
        if let Some(version) = other_film {
            return Box::pin(self.play(Request { version: Some(version), ..request }, refresher)).await;
        }
        watching.sort();
        watching.dedup();
        Ok(Err(if unreachable > 0 {
            Refusal::Unreachable
        } else if !watching.is_empty() {
            Refusal::Busy { watching }
        } else if unsupported {
            Refusal::Unsupported
        } else {
            Refusal::NotPlayable
        }))
    }

    /// Takes one of the source's streams, or joins people already watching the
    /// channel.
    fn reserve(&self, origin: &Origin, version: i64) -> Reserved {
        let mut state = self.state.lock().unwrap();
        state.streams.retain(|s| !s.closed.is_cancelled());
        let live = origin.kind == Kind::Live;
        let shared = state.streams.iter().find(|s| live && s.version == version && !s.stop.is_cancelled());
        if let Some(stream) = shared {
            return Reserved::Shared(stream.clone());
        }
        let using: Vec<_> = state.streams.iter().filter(|s| s.source == origin.source).collect();
        if using.len() >= usize::from(origin.streams) {
            if let Some(ending) = using.iter().find(|s| s.stop.is_cancelled()) {
                return Reserved::Soon(ending.closed.clone());
            }
            let viewers = state.viewers.values().filter(|v| v.stream.source == origin.source);
            return Reserved::Busy(viewers.map(|v| v.name.clone()).collect());
        }
        let stream = Arc::new(Stream {
            source: origin.source.clone(),
            version,
            live,
            folder: self.folder.path().join(new_id()),
            stop: CancellationToken::new(),
            closed: CancellationToken::new(),
            media: tokio::sync::OnceCell::new(),
            lost: Arc::default(),
            at: tokio::sync::OnceCell::new(),
            watched: AtomicU32::new(0),
        });
        state.streams.push(stream.clone());
        Reserved::New(stream)
    }

    /// Nothing if the device cannot show it.
    async fn start(
        &self,
        stream: &Arc<Stream>,
        first: bool,
        chosen: Chosen<'_>,
        name: &str,
    ) -> Result<Option<Playing>> {
        // Watching from now on, so that the stream does not end under us.
        let viewer = new_id();
        self.state.lock().unwrap().viewers.insert(
            viewer.clone(),
            Viewer {
                stream: stream.clone(),
                name: name.to_owned(),
                player: chosen.request.player.clone(),
                seen: Instant::now(),
            },
        );
        let started = async {
            let media = if first {
                let media = self.launch(stream, &chosen).await;
                let _ = stream.media.set(media.as_ref().ok().cloned().flatten());
                media?
            } else {
                tokio::time::timeout(START_WITHIN, async {
                    loop {
                        match stream.media.get() {
                            Some(media) => break media.clone(),
                            None => tokio::time::sleep(Duration::from_millis(50)).await,
                        }
                    }
                })
                .await?
            };
            if media.as_ref().is_none_or(|m| !chosen.request.codecs.contains(&m.codec)) {
                return anyhow::Ok(None);
            }
            wait_for_picture(stream, chosen.patience).await?;
            let at = match stream.live {
                true => 0.0,
                false => *stream.at.get_or_try_init(|| beginning(&stream.folder)).await?,
            };
            Ok(media.map(|m| (m, at)))
        };
        match started.await {
            Ok(Some((media, at))) => {
                let audio_playing = chosen.audio(&media);
                Ok(Some(Playing {
                    address: format!("/api/stream/{viewer}/{PLAYLIST}"),
                    id: viewer,
                    version: chosen.version,
                    at,
                    duration: media.duration,
                    subtitles_suggested: chosen.subtitles(&media, audio_playing),
                    audio: media.audio,
                    audio_playing,
                    subtitles: media.subtitles,
                }))
            }
            refused => {
                self.state.lock().unwrap().viewers.remove(&viewer);
                refused.map(|_| None)
            }
        }
    }

    /// Looks at the file, then starts repackaging it.
    async fn launch(&self, stream: &Arc<Stream>, chosen: &Chosen<'_>) -> Result<Option<Media>> {
        std::fs::create_dir_all(&stream.folder)?;
        let line = new_id();
        // Two minutes ahead are plenty; the rest of a film may never be watched.
        let ahead = stream.clone();
        let checked = Mutex::new((Instant::now(), false));
        let enough = move || {
            // Asked for every few kilobytes.
            let mut checked = checked.lock().unwrap();
            if !ahead.live && checked.0.elapsed() > Duration::from_millis(250) {
                *checked = (Instant::now(), ahead.seconds_ahead() >= AHEAD_SECONDS);
            }
            checked.1
        };
        let address = self.relay.open(&line, chosen.url.clone(), stream.live, Box::new(enough), stream.lost.clone());
        let key = (chosen.version, chosen.remote_id.clone());
        let known = self.state.lock().unwrap().media.get(&key).cloned();
        let rules = self.store.read().rules.clone();
        let media = match known {
            Some(media) => Ok(media),
            None => tokio::select! {
                media = look_at(&address, stream.live, chosen.patience, &rules) => media,
                () = stream.stop.cancelled() => Err(anyhow::anyhow!("not wanted any more")),
            },
        };
        let command = match &media {
            Ok(media) if chosen.request.codecs.contains(&media.codec) => {
                self.state.lock().unwrap().media.insert(key, media.clone());
                Some(repackage(&address, stream, media, chosen))
            }
            _ => None,
        };
        let child = command.map(|mut c| c.spawn()).transpose().context("starting ffmpeg");
        let Ok(Some(mut child)) = child else {
            self.relay.close(&line).await;
            stream.stop.cancel();
            stream.closed.cancel();
            child?;
            return media.map(|_| None);
        };
        let (stream, relay) = (stream.clone(), self.relay.clone());
        tokio::spawn(async move {
            tokio::select! {
                status = child.wait() => {
                    if let Ok(status) = status && !status.success() {
                        eprintln!("ffmpeg stopped: {status}");
                    }
                }
                () = stream.stop.cancelled() => { let _ = child.kill().await; }
            }
            relay.close(&line).await;
            stream.closed.cancel();
        });
        media.map(Some)
    }

    /// The file a viewer's player asks for, by a name we wrote ourselves. Nothing
    /// if the stream ended or failed: play again.
    pub async fn part(&self, viewer: &str, name: &str) -> Option<Vec<u8>> {
        let ours = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') && !name.starts_with('.');
        let stream = {
            let mut state = self.state.lock().unwrap();
            let viewer = state.viewers.get_mut(viewer).filter(|_| ours)?;
            viewer.seen = Instant::now();
            viewer.stream.clone()
        };
        if name == PLAYLIST {
            let list = stream.playlist();
            if list.is_none() && !stream.stop.is_cancelled() {
                eprintln!("a stream of {} failed", stream.source);
                self.state.lock().unwrap().failures.insert(stream.version, Instant::now());
                // Free for the next one.
                stream.stop.cancel();
            }
            return list.map(String::into_bytes);
        }
        if let Some(number) = part_number(name) {
            stream.watched.store(number, Ordering::Relaxed);
        }
        tokio::fs::read(stream.folder.join(name)).await.ok()
    }

    /// Returns once the stream is free for someone else.
    pub async fn stop(&self, viewer: &str) {
        let unused = {
            let mut state = self.state.lock().unwrap();
            let Some(gone) = state.viewers.remove(viewer) else { return };
            let still_watched = state.viewers.values().any(|v| Arc::ptr_eq(&v.stream, &gone.stream));
            (!still_watched).then_some(gone.stream)
        };
        if let Some(stream) = unused {
            self.end(&stream).await;
        }
    }

    async fn end(&self, stream: &Stream) {
        stream.stop.cancel();
        stream.closed.cancelled().await;
        let _ = tokio::fs::remove_dir_all(&stream.folder).await;
    }
}

struct Chosen<'a> {
    version: i64,
    remote_id: String,
    url: String,
    request: &'a Request,
    language: &'a str,
    market: &'a str,
    original: bool,
    /// How long to wait for a picture.
    patience: Duration,
}

impl Chosen<'_> {
    /// The best of `tracks` made for one of these purposes, the first being
    /// preferred, then the person's own country.
    fn best<'t>(&self, tracks: impl Iterator<Item = &'t Track>, purposes: &[Purpose]) -> Option<usize> {
        let foreign = |t: &Track| match &t.market {
            Some(m) if m == self.market => 0,
            Some(m) if t.language.as_ref() != Some(m) => 2,
            _ => 1,
        };
        let rank = |t: &'t Track| Some(((purposes.iter().position(|p| *p == t.purpose)?, foreign(t)), t.index));
        tracks.filter_map(rank).min().map(|(_, index)| index)
    }

    fn audio(&self, media: &Media) -> Option<usize> {
        const USUAL: &[Purpose] = &[Purpose::Everything, Purpose::Described];
        let mine = |t: &&Track| (t.language.as_deref() == Some(self.language)) != self.original;
        let asked = media.audio.iter().find(|t| Some(t.index) == self.request.audio).map(|t| t.index);
        asked
            .or_else(|| self.best(media.audio.iter().filter(mine), USUAL))
            .or_else(|| self.best(media.audio.iter(), USUAL))
            .or(media.audio.first().map(|t| t.index))
    }

    /// Everything that is said if the sound is in another language, otherwise
    /// only the foreign parts.
    fn subtitles(&self, media: &Media, audio: Option<usize>) -> Option<usize> {
        let sound = media.audio.iter().find(|t| Some(t.index) == audio).and_then(|t| t.language.as_deref());
        let purposes: &[Purpose] = match sound {
            Some(language) if language == self.language => &[Purpose::Forced],
            // Unknown: most likely what the person asked for.
            None if !self.original => return None,
            _ => &[Purpose::Everything, Purpose::Hearing, Purpose::Forced],
        };
        self.best(media.subtitles.iter().filter(|t| t.language.as_deref() == Some(self.language)), purposes)
    }
}

/// Files name languages with three letters, in two standards.
fn language(code: &str) -> Option<String> {
    const CODES: &[(&str, &[&str])] = &[
        ("ar", &["ara"]),
        ("bg", &["bul"]),
        ("cs", &["cze", "ces"]),
        ("da", &["dan"]),
        ("de", &["ger", "deu"]),
        ("el", &["gre", "ell"]),
        ("en", &["eng"]),
        ("es", &["spa"]),
        ("et", &["est"]),
        ("fi", &["fin"]),
        ("fr", &["fre", "fra"]),
        ("he", &["heb"]),
        ("hi", &["hin"]),
        ("hr", &["hrv"]),
        ("hu", &["hun"]),
        ("id", &["ind"]),
        ("it", &["ita"]),
        ("ja", &["jpn"]),
        ("ko", &["kor"]),
        ("lt", &["lit"]),
        ("lv", &["lav"]),
        ("nl", &["dut", "nld"]),
        ("no", &["nor", "nob"]),
        ("pl", &["pol"]),
        ("pt", &["por"]),
        ("ro", &["rum", "ron"]),
        ("ru", &["rus"]),
        ("sk", &["slo", "slk"]),
        ("sl", &["slv"]),
        ("sq", &["alb", "sqi"]),
        ("sr", &["srp"]),
        ("sv", &["swe"]),
        ("th", &["tha"]),
        ("tr", &["tur"]),
        ("uk", &["ukr"]),
        ("vi", &["vie"]),
        ("zh", &["chi", "zho"]),
    ];
    let code = code.to_lowercase();
    CODES.iter().find(|(two, three)| *two == code || three.contains(&code.as_str())).map(|(two, _)| (*two).to_owned())
}

/// Asks ffprobe what a file contains.
async fn look_at(address: &str, live: bool, patience: Duration, rules: &Rules) -> Result<Media> {
    #[derive(Deserialize)]
    struct Report {
        streams: Vec<Found>,
        format: Option<Format>,
    }
    #[derive(Deserialize)]
    struct Format {
        duration: Option<String>,
    }
    #[derive(Deserialize)]
    struct Found {
        index: usize,
        codec_type: String,
        codec_name: Option<String>,
        #[serde(default)]
        tags: HashMap<String, String>,
        #[serde(default)]
        disposition: HashMap<String, u8>,
    }
    let mut command = Command::new("ffprobe");
    command.args(["-v", "error", "-print_format", "json", "-show_streams", "-show_format"]);
    if live {
        command.args(LOOK_BRIEFLY);
    }
    command.arg(address).stdin(Stdio::null()).kill_on_drop(true);
    let output = tokio::time::timeout(patience, command.output())
        .await
        .context("the source is too slow")?
        .context("starting ffprobe")?;
    let report: Report = serde_json::from_slice(&output.stdout).context("nothing to play there")?;
    let tracks = |kind: &str, codecs: &[&str]| -> Vec<Track> {
        let wanted = |f: &&Found| {
            f.codec_type == kind && (codecs.is_empty() || f.codec_name.as_deref().is_some_and(|c| codecs.contains(&c)))
        };
        let track = |f: &Found| {
            let name = f.tags.get("title").cloned();
            // "fr" or "fre", sometimes "fr-CA".
            let code = f.tags.get("language").map_or("", String::as_str);
            let (code, region) = code.split_once('-').unwrap_or((code, ""));
            let language = language(code);
            let words = text::key(&format!("{region} {}", name.as_deref().unwrap_or_default()));
            let words: Vec<_> = words.split_whitespace().collect();
            let flagged = |flag: &str| f.disposition.get(flag) == Some(&1);
            let declared = [
                ("comment", Purpose::Commentary),
                ("visual_impaired", Purpose::Described),
                ("forced", Purpose::Forced),
                ("hearing_impaired", Purpose::Hearing),
            ];
            let declared = declared.into_iter().find(|(flag, _)| flagged(flag)).map(|(_, purpose)| purpose);
            Track {
                index: f.index,
                market: language.as_deref().and_then(|l| rules.accent(l, &words)).map(str::to_owned),
                purpose: declared
                    .or_else(|| rules.purpose(&words))
                    .filter(|p| kind == "subtitle" || !matches!(p, Purpose::Forced | Purpose::Hearing))
                    .unwrap_or_default(),
                language,
                name,
            }
        };
        report.streams.iter().filter(wanted).map(track).collect()
    };
    let picture = report.streams.iter().find_map(|f| match f.codec_name.as_deref() {
        // Cover pictures.
        Some("mjpeg" | "png" | "bmp" | "gif") => None,
        Some(codec) if f.codec_type == "video" => Some((f.index, codec.to_owned())),
        _ => None,
    });
    let Some((video, codec)) = picture else { bail!("no picture in there") };
    Ok(Media {
        video,
        codec,
        audio: tracks("audio", &[]),
        // The others are images, which only a conversion of the picture shows.
        subtitles: tracks("subtitle", &["subrip", "ass", "ssa", "mov_text", "webvtt"]),
        duration: report.format.and_then(|f| f.duration?.parse::<f64>().ok()).filter(|_| !live).map(|d| d as u32),
    })
}

fn repackage(address: &str, stream: &Stream, media: &Media, chosen: &Chosen) -> Command {
    let mut c = Command::new("ffmpeg");
    // Joining a channel in the middle of a picture always gives errors.
    let tell = if stream.live { "fatal" } else { "error" };
    c.args(["-nostdin", "-v", tell, "-fflags", "+genpts"]);
    // Sources hang up on films that are paused for long.
    c.args([
        "-reconnect",
        "1",
        "-reconnect_streamed",
        "1",
        "-reconnect_on_network_error",
        "1",
        "-reconnect_delay_max",
        "4",
    ]);
    if stream.live {
        c.args(["-reconnect_at_eof", "1"]).args(LOOK_BRIEFLY);
    } else {
        // A picture starts at a key frame, often seconds before what is asked.
        // Each output would be moved to zero by its own first time, and the
        // subtitles would not match: they keep the times of the film instead.
        c.args(["-copyts", "-start_at_zero"]);
        c.args(["-noaccurate_seek", "-ss", &chosen.request.at.to_string()]);
    }
    c.args(["-i", address, "-map", &format!("0:{}", media.video)]);
    if let Some(audio) = chosen.audio(media) {
        c.args(["-map", &format!("0:{audio}"), "-c:a", "aac", "-b:a", "192k", "-ac", "2"]);
    }
    c.args(["-c:v", "copy"]);
    if media.codec == "hevc" {
        c.args(["-tag:v", "hvc1"]);
    }
    c.args(["-f", "hls", "-hls_segment_type", "fmp4", "-hls_time", &SEGMENT_SECONDS.to_string()]);
    c.arg("-hls_segment_filename").arg(stream.folder.join("part-%d.m4s"));
    if stream.live {
        c.args(["-hls_list_size", &(REWIND_SECONDS / SEGMENT_SECONDS).to_string()]);
        c.args(["-hls_flags", "delete_segments+independent_segments+temp_file+program_date_time"]);
    } else {
        c.args(["-hls_playlist_type", "event", "-hls_flags", "independent_segments+temp_file"]);
        // Browsers disagree about a picture that does not start at zero.
        c.args(["-avoid_negative_ts", "make_zero"]);
    }
    c.arg(stream.folder.join(PLAYLIST));
    if !stream.live {
        for (track, file) in [(Some(media.video), FIRST_PICTURE), (chosen.audio(media), FIRST_SOUND)] {
            let Some(track) = track else { continue };
            c.args(["-map", &format!("0:{track}"), "-c", "copy", "-frames", "1", "-flush_packets", "1"]);
            c.args(["-f", "framecrc"]).arg(stream.folder.join(file));
        }
        for track in &media.subtitles {
            c.args(["-map", &format!("0:{}", track.index), "-c:s", "webvtt", "-flush_packets", "1"]);
            c.arg(stream.folder.join(format!("subtitles-{}.vtt", track.index)));
        }
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).kill_on_drop(true);
    c
}

/// The time in the film of the first packet of a track, as written by FFmpeg.
fn first_time(packets: &str) -> Option<f64> {
    // "#tb 0: 1/1000", then "0, decoded at, shown at, ...".
    let time = packets.lines().find(|l| !l.starts_with('#'))?.split(',').nth(1)?.trim();
    let (over, under) = packets.lines().find_map(|l| l.strip_prefix("#tb 0: "))?.split_once('/')?;
    Some(time.parse::<f64>().ok()? * over.parse::<f64>().ok()? / under.parse::<f64>().ok()?)
}

/// The time in the film of the start of the playlist: its picture or its sound,
/// whichever comes first.
async fn beginning(folder: &Path) -> Result<f64> {
    let first = |file: &str| first_time(&std::fs::read_to_string(folder.join(file)).unwrap_or_default());
    // Written before the first part, but by other threads of FFmpeg.
    let mut tries = 0;
    loop {
        match (first(FIRST_PICTURE), first(FIRST_SOUND)) {
            (Some(picture), Some(sound)) => return Ok(picture.min(sound).max(0.0)),
            // There may be no sound.
            (Some(picture), None) if tries > 5 => return Ok(picture.max(0.0)),
            _ if tries > 40 => bail!("the first picture has no time"),
            _ => tokio::time::sleep(Duration::from_millis(50)).await,
        }
        tries += 1;
    }
}

async fn wait_for_picture(stream: &Stream, patience: Duration) -> Result<()> {
    let playlist = stream.folder.join(PLAYLIST);
    let ready = async {
        while !playlist.exists() {
            if stream.closed.is_cancelled() && !playlist.exists() {
                bail!("the stream ended before it started");
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Ok(())
    };
    tokio::time::timeout(patience, ready).await.context("no picture in time")?
}
