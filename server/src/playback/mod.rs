//! Playing: choosing a version, respecting the streams each source allows, and
//! trying another one when it fails.

pub mod clock;
pub mod ffmpeg;
pub mod keyframes;
pub mod relay;
pub mod subtitles;
pub mod tracks;

use crate::catalogue::Shared;
use crate::catalogue::entry::Kind;
use crate::catalogue::rules::Quality;
use crate::playback::clock::{Clock, Clocks, since};
use crate::playback::ffmpeg::{
    Cut, END, Media, NoPicture, PLAYLIST, Start, beginning, look_at, part_number, parts, repackage, until,
};
use crate::playback::keyframes::Wanted;
use crate::playback::relay::{Address, Enough, Relay, Sent};
use crate::playback::tracks::{Listener, Track, complete};
use crate::sources::Origin;
use crate::sources::refresh::Refresher;
use crate::sources::xtream::{Client, Login};
use crate::store::{DAY, Version, Viewer, now};
use anyhow::{Context, Result};
use jiff::tz::TimeZone;
use rand::distr::{Alphanumeric, SampleString};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;
use utoipa::ToSchema;

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct Request {
    pub profile: i64,
    pub title: String,
    /// For an episode.
    pub season: Option<u16>,
    pub number: Option<u16>,
    /// Where to start. For a film or an episode: seconds from the beginning,
    /// which is the default. For a channel: a past moment in Unix seconds, or
    /// what is on now.
    pub at: Option<i64>,
    /// If `at` was counted back from what a channel shows live: the delay that
    /// was believed, `Playing::delay` or zero.
    pub delay: Option<f64>,
    /// Going back on a channel: the moment that was being watched. The answer is
    /// before it, also when the source kept nothing just before.
    pub before: Option<f64>,
    /// Chosen by the person; otherwise the best one is.
    pub version: Option<i64>,
    /// One of `Playing::qualities`, chosen by the person. Also used for what is
    /// like `version`, if both are given.
    pub quality: Option<Quality>,
    /// An audio track of `Playing::audio`.
    pub audio: Option<usize>,
    /// A language of the sound chosen by the person, for a version whose tracks
    /// are not known yet.
    pub sound: Option<String>,
    /// What the device can show: "h264", "hevc", "av1"...
    pub codecs: Vec<String>,
    /// The highest useful quality for the screen.
    pub screen: Option<Quality>,
    /// Versions that just failed in this player, or that the person does not want:
    /// they show something else than they should. Similar ones are tried before.
    #[serde(default)]
    pub avoid: Vec<i64>,
    /// A random name the player keeps while it is open. One player plays one
    /// thing: a new request ends the previous one, even if it is still starting.
    pub player: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Playing {
    /// To stop it.
    pub id: String,
    pub version: i64,
    /// Where the player finds the HLS playlist.
    pub address: String,
    /// Exactly where the playlist starts, counted like `Request::at`: a little
    /// before what was asked, where the picture can start. Nothing for a channel
    /// that is watched live.
    pub at: Option<f64>,
    /// Where to start watching, in seconds from there. There may be no picture
    /// before.
    pub from: f64,
    /// How many seconds late a channel is received live, if that is known. What
    /// was `now - delay` is on.
    pub delay: Option<f64>,
    /// Unknown for a channel.
    pub duration: Option<u32>,
    pub quality: Quality,
    /// What the person can choose, best first. "sd" also stands for unknown.
    pub qualities: Vec<Quality>,
    /// This version and those a person would not tell from it: the same language
    /// and quality. Another one can be right when this one shows something else.
    pub versions: Vec<i64>,
    pub audio: Vec<Track>,
    pub audio_playing: Option<usize>,
    /// Each at `subtitles-<index>.vtt`, next to the playlist. Their times count
    /// from the beginning of the film, not of the playlist. `main.m3u8`, there
    /// too, is for players that show them by themselves: each has its number for
    /// a name.
    pub subtitles: Vec<Track>,
    pub subtitles_suggested: Option<usize>,
    /// The one of `qualities` that has the complete subtitles in the person's
    /// language, if it is known and this version has none.
    pub subtitles_in: Option<Quality>,
}

/// Why nothing plays, in terms a person can act on.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(tag = "reason", rename_all = "kebab-case")]
pub enum Refusal {
    /// Every stream the sources allow is in use, or every screen the account has.
    /// `watching` are the people of the same account who use some: nothing is
    /// said of the others, so there can be none.
    Busy { watching: Vec<String> },
    /// The sources did not deliver.
    Unreachable,
    /// The device cannot show any version.
    Unsupported,
    /// The title comes from a file, not from a subscription.
    NotPlayable,
    /// No source kept that moment of the channel.
    NoReplay,
    /// The same player asked for something else meanwhile.
    Replaced,
}

struct Stream {
    /// For messages.
    source: String,
    /// `Origin::subscription`.
    subscription: String,
    /// Of a source that an account added for itself.
    personal: bool,
    version: i64,
    start: Start,
    folder: PathBuf,
    stop: CancellationToken,
    /// The connection to the source is closed.
    closed: CancellationToken,
    media: tokio::sync::OnceCell<Option<Media>>,
    /// The source refuses to go on.
    lost: Arc<AtomicBool>,
    /// The moments of a channel at which its first picture was shown, and to
    /// start at.
    from: std::sync::OnceLock<(f64, f64)>,
    /// `Playing::at` and `Playing::from`, once there is a picture.
    placed: tokio::sync::OnceCell<(f64, f64)>,
    /// The number of the last part a viewer asked for.
    watched: AtomicU32,
    /// The highest one: a playlist must never lose what it had.
    furthest: AtomicU32,
}

/// Someone in front of a stream.
struct Spectator {
    stream: Arc<Stream>,
    account: i64,
    name: String,
    player: String,
    seen: Instant,
}

/// Someone who wants to watch.
struct Claim<'a> {
    account: i64,
    name: &'a str,
    player: &'a str,
    /// `Rights::screens` of their account.
    screens: Option<u8>,
}

enum Reserved {
    /// A stream to start, and the name of its viewer.
    New(Arc<Stream>, String),
    Shared(Arc<Stream>, String),
    /// Someone just stopped: when their connection is closed.
    Soon(CancellationToken),
    /// Who is using streams, of the same account.
    Busy(Vec<String>),
}

/// One of a source's streams, lent to fetch a file. It ends when it is dropped:
/// by then, the connection must be closed.
pub struct Loan {
    /// Someone wants to watch.
    pub stop: CancellationToken,
    closed: CancellationToken,
}

impl Drop for Loan {
    fn drop(&mut self) {
        self.closed.cancel();
    }
}

struct Lent {
    subscription: String,
    stop: CancellationToken,
    closed: CancellationToken,
}

#[derive(Default)]
struct State {
    viewers: HashMap<String, Spectator>,
    /// Every stream that may still have a connection to its source.
    streams: Vec<Arc<Stream>>,
    /// The same for what is fetched.
    loans: Vec<Lent>,
    /// When someone last stopped watching from a subscription.
    left: HashMap<String, Instant>,
    /// The latest request of each player. The numbers never go back.
    requests: HashMap<String, u64>,
    asked: u64,
    media: HashMap<(i64, String), Media>,
    clocks: Clocks,
    /// The clocks of the sources, by address.
    zones: HashMap<String, TimeZone>,
    /// When versions failed.
    failures: HashMap<i64, Instant>,
    /// Versions opened only to know their subtitles.
    looked_at: HashSet<i64>,
}

impl State {
    /// How many streams of a subscription may still be connected.
    fn used(&mut self, subscription: &str) -> usize {
        self.streams.retain(|s| !s.closed.is_cancelled());
        self.loans.retain(|l| !l.closed.is_cancelled());
        self.streams.iter().filter(|s| s.subscription == subscription).count()
            + self.loans.iter().filter(|l| l.subscription == subscription).count()
    }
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
/// Sources take more than a second for each version of a series.
const ALL_VERSIONS_WITHIN: Duration = Duration::from_secs(3);
const START_WITHIN: Duration = Duration::from_secs(25);
/// The same while there are other versions to try.
const START_SOON: Duration = Duration::from_secs(12);
/// The same for a version that failed lately, and for the past of a channel: it
/// comes at once or was not kept.
const START_AGAIN: Duration = Duration::from_secs(8);
/// Recordings usually start within a second.
const LOOK_WITHIN: Duration = Duration::from_secs(4);
/// How much later a film may start, once, to know the subtitles of its other
/// versions.
const LOOK_AT_OTHERS_WITHIN: Duration = Duration::from_secs(3);
/// Where to look when nothing was kept, each counted from the one before.
const MINUTES_FURTHER: [i64; 5] = [1, 2, 4, 8, 16];
const LATELY: i64 = 15 * 60;
/// Trying more versions for longer would only make the person wait.
const GIVE_UP_AFTER: Duration = Duration::from_secs(15);
const MOST_FAILURES: u32 = 3;
/// Versions that failed are tried after similar ones for this long.
const FAILURE_COUNTS: Duration = Duration::from_secs(10 * 60);
/// A channel has failed when nothing comes for so long, or for three times the
/// length of its parts. By then, the picture stands still.
const SILENT_AFTER: Duration = Duration::from_secs(6);
const AHEAD_SECONDS: f64 = 120.0;
/// Who stops often starts something else at once.
const LENT_AFTER: Duration = Duration::from_secs(5);

fn new_id() -> String {
    Alphanumeric.sample_string(&mut rand::rng(), 24)
}

/// Versions a person understands come first.
pub fn suits(v: &Version, market: &str, original: bool) -> impl Ord + use<> {
    (
        v.doubt.is_some(),
        v.market.as_deref().is_some_and(|m| m != market),
        // Several languages suit everyone.
        !v.multi_audio && v.subtitled != original,
    )
}

pub fn quality(v: &Version) -> Quality {
    v.quality.unwrap_or(Quality::Sd)
}

/// The best picture for this screen comes first.
fn picture(v: &Version, screen: Quality) -> impl Ord + use<> {
    let quality = quality(v);
    (
        // Too large only costs bandwidth, too small is ugly.
        quality > screen,
        std::cmp::Reverse(quality.min(screen)),
        // Dolby Vision without fallback shows wrong colours in browsers.
        v.hdr.is_some(),
        std::cmp::Reverse(v.kbps),
    )
}

impl Stream {
    fn past(&self) -> bool {
        matches!(self.start, Start::Past(_))
    }

    /// Received but not watched yet.
    fn seconds_ahead(&self) -> f64 {
        let watched = self.watched.load(Ordering::Relaxed);
        let list = std::fs::read_to_string(self.folder.join(PLAYLIST)).unwrap_or_default();
        parts(&list).filter(|(number, _)| *number > watched).map(|(_, length)| length).sum()
    }

    /// Two minutes ahead are plenty; the rest of a film may never be watched.
    fn enough(self: &Arc<Self>) -> Enough {
        let stream = self.clone();
        let checked = Mutex::new((Instant::now(), false));
        Box::new(move || {
            // Asked for every few kilobytes.
            let mut checked = checked.lock().unwrap();
            if !matches!(stream.start, Start::Live) && checked.0.elapsed() > Duration::from_millis(250) {
                *checked = (Instant::now(), stream.seconds_ahead() >= AHEAD_SECONDS);
            }
            checked.1
        })
    }

    /// The playlist for a player, or nothing once there is no more to watch
    /// because the stream failed.
    fn playlist(&self) -> Option<String> {
        let path = self.folder.join(PLAYLIST);
        let list = std::fs::read_to_string(&path).ok()?;
        let over = self.closed.is_cancelled() || self.lost.load(Ordering::Relaxed);
        if let Start::Live = self.start {
            let usual = parts(&list).map(|(_, length)| length).fold(0.0, f64::max);
            let patience = SILENT_AFTER.max(Duration::from_secs_f64(usual * 3.0));
            let silent = std::fs::metadata(&path).ok()?.modified().ok()?.elapsed().is_ok_and(|t| t > patience);
            return (!over && !silent).then_some(list);
        }
        let ended = list.contains(END);
        // The player asks for what follows.
        if self.past() && ended && !self.lost.load(Ordering::Relaxed) {
            return Some(until(&list, self.furthest.load(Ordering::Relaxed), AHEAD_SECONDS).to_owned());
        }
        let received =
            self.placed.get().map_or(0.0, |(at, _)| *at) + parts(&list).map(|(_, length)| length).sum::<f64>();
        let whole = match self.media.get().and_then(|m| m.as_ref()?.duration) {
            // The end of the picture is not exactly that of the file.
            Some(length) => received + f64::max(20.0, f64::from(length) * 0.02) >= f64::from(length),
            None => ended,
        };
        if whole || !(ended || over) {
            return Some(until(&list, self.furthest.load(Ordering::Relaxed), AHEAD_SECONDS).to_owned());
        }
        // The tools write an end when the source hangs up. What was received can
        // still be watched, but it must not look like the end of the film.
        let last = parts(&list).last().map_or(0, |(number, _)| number);
        (self.watched.load(Ordering::Relaxed) < last).then(|| list.replace(END, ""))
    }

    async fn subtitles(&self, file: subtitles::File) -> Option<String> {
        let list = || self.playlist();
        Some(match file {
            subtitles::File::Everything => subtitles::everything(&self.media.get()?.as_ref()?.subtitles),
            subtitles::File::Playlist { track } => subtitles::playlist(track, &list()?),
            subtitles::File::Part { track, number } => {
                let text = tokio::fs::read_to_string(self.folder.join(format!("subtitles-{track}.vtt"))).await.ok()?;
                let (at, _) = self.placed.get()?;
                subtitles::part(&text, &list()?, number, *at)
            }
        })
    }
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

    /// Plays with the sources that this person may use, their own first.
    pub async fn play(
        &self,
        viewer: Viewer,
        request: Request,
        refresher: &Refresher,
    ) -> Result<Result<Playing, Refusal>> {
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
        // catalogue made again. All versions are better than one, but not at any
        // price.
        if request.season.is_some() {
            refresher.ask_about(viewer, &request.title)?;
            refresher.first_answer(viewer, &request.title).await?;
            refresher.every_answer(viewer, &request.title, ALL_VERSIONS_WITHIN).await?;
        }
        let (profile, channel, versions, episodes, spoken, screens) = {
            let store = self.store.seen_by(viewer);
            let screens = store.screens_of(viewer.account)?;
            let profile = store.profile(request.profile)?.context("no such profile")?;
            let channel = store.title(&request.title)?.is_some_and(|t| t.kind == Kind::Live);
            let spoken = store.original_language(&request.title)?;
            (profile, channel, store.versions(&request.title)?, store.source_episodes(&request.title)?, spoken, screens)
        };
        if request.season.is_some() && episodes.is_empty() {
            return Ok(Err(Refusal::Unreachable));
        }
        let person = &profile.profile;
        let start = match request.at {
            None if channel => Start::Live,
            Some(moment) if channel => Start::Past(Cut::at(moment)),
            at => Start::Film(at.unwrap_or(0).max(0)),
        };
        let past = matches!(start, Start::Past(_));
        // What this device could play, if the source delivers.
        let playable = |v: &Version| {
            let kept = |from: i64| (now() - i64::from(v.catchup_days) * DAY..now()).contains(&from);
            let has_episode = match (request.season, request.number) {
                (Some(season), Some(number)) => {
                    episodes.iter().any(|(id, e)| *id == v.id && (e.season, e.number) == (season, number))
                }
                _ => true,
            };
            has_episode && (!past || request.at.is_some_and(kept))
        };
        let mut versions = versions;
        versions.retain(playable);
        if past && versions.is_empty() {
            return Ok(Err(Refusal::NoReplay));
        }
        let every = versions.clone();
        let supported = |v: &Version| v.video_codec.as_ref().is_none_or(|c| request.codecs.contains(c));
        let kin = |a: &Version, b: &Version| match request.version {
            Some(_) => (&a.market, a.subtitled, a.multi_audio) == (&b.market, b.subtitled, b.multi_audio),
            None => suits(a, &person.market, person.original) == suits(b, &person.market, person.original),
        };
        // What the person gets by choosing another quality.
        let is_other =
            |a: &Version, b: &Version| a.doubt.is_none() && supported(a) && kin(a, b) && quality(a) != quality(b);
        let screen = request.screen.unwrap_or(Quality::Uhd);
        // The person's choice counts as long as it works.
        if let Some(chosen) = request.version.filter(|v| !request.avoid.contains(v)) {
            let like = every.iter().find(|v| v.id == chosen).filter(|_| request.quality.is_some());
            versions.retain(|v| v.id == chosen || like.is_some_and(|l| kin(v, l)));
        }
        let failed: HashSet<i64> = {
            let mut state = self.state.lock().unwrap();
            state.failures.retain(|_, since| since.elapsed() < FAILURE_COUNTS);
            state.failures.keys().copied().collect()
        };
        let asked = match (request.season, request.number, request.at) {
            (Some(season), Some(number), _) => format!("{} {season}x{number}", request.title),
            (.., Some(moment)) => format!("{} at {moment}", request.title),
            _ => request.title.clone(),
        };
        // Sources that did not deliver now.
        let mut troubled: HashSet<i64> = HashSet::new();
        let began = Instant::now();

        let claim = Claim { account: viewer.account, name: &person.name, player: &request.player, screens };
        let mut watching: Vec<String> = Vec::new();
        let (mut busy, mut unsupported, mut unreachable) = (false, false, 0);
        // The best version that turned out to be another film.
        let mut other_film = None;
        let mut sure = versions.iter().filter(|v| v.doubt.is_none()).count();
        loop {
            let order = |v: &Version| {
                let trouble = (request.avoid.contains(&v.id), failed.contains(&v.id), troubled.contains(&v.source_id));
                let other = request.quality.is_some_and(|q| q != quality(v));
                // What the fewest people may use leaves the most to the others.
                let common = (!v.personal, !v.reserved);
                (suits(v, &person.market, person.original), trouble, other, common, picture(v, screen))
            };
            let Some(best) = (0..versions.len()).min_by_key(|i| order(&versions[*i])) else { break };
            let version = versions.remove(best);
            sure -= usize::from(version.doubt.is_none());
            let Some(origin) = self.store.read().origin(version.id)? else { continue };
            let Some(login) = &origin.login else { continue };
            if !supported(&version) {
                unsupported = true;
                continue;
            }
            let file = |origin: &Origin, version: i64| match (request.season, request.number) {
                (Some(season), Some(number)) => {
                    let mut files = episodes.iter().filter(|(id, _)| *id == version);
                    let (_, e) = files.find(|(_, e)| (e.season, e.number) == (season, number))?;
                    Some((e.remote_id.clone(), e.extension.clone()))
                }
                _ => Some((origin.remote_id.clone(), origin.extension.clone())),
            };
            let Some((remote_id, extension)) = file(&origin, version.id) else { continue };
            let address: Box<dyn Fn(Start) -> Address + Send + Sync> = match start {
                Start::Live | Start::Film(_) => {
                    let url = login.stream(origin.kind, &remote_id, extension.as_deref())?;
                    Box::new(move |_| {
                        let url = url.clone();
                        Arc::new(move || url.clone())
                    })
                }
                Start::Past(cut) => match self.zone(login).await {
                    Ok(zone) => {
                        let (login, id) = (login.clone(), remote_id.clone());
                        login.replay(&id, cut.file, cut.minutes(), &zone)?;
                        Box::new(move |start| {
                            let Start::Past(cut) = start else { unreachable!("a past moment stays one") };
                            let (login, id, zone) = (login.clone(), id.clone(), zone.clone());
                            Arc::new(move || login.replay(&id, cut.file, cut.minutes(), &zone).expect("worked before"))
                        })
                    }
                    Err(e) => {
                        eprintln!("could not play {asked} from {}: {e:#}", origin.source);
                        unreachable += 1;
                        continue;
                    }
                },
            };
            if replaced() {
                return Ok(Err(Refusal::Replaced));
            }
            let mut others = Vec::new();
            if let Start::Film(_) = start {
                // With the connection that this stream has: another source may have none left.
                let unknown = |v: &&Version| v.subtitles.is_none() && v.source_id == version.source_id;
                let mut unknown: Vec<_> = every.iter().filter(unknown).filter(|v| is_other(v, &version)).collect();
                unknown.sort_by_key(|v| picture(v, screen));
                for v in unknown {
                    let Some(origin) = self.store.read().origin(v.id)? else { continue };
                    let Some((remote_id, extension)) = file(&origin, v.id) else { continue };
                    let address = login.stream(origin.kind, &remote_id, extension.as_deref())?;
                    others.push(Other { version: v.id, remote_id, address });
                }
            }
            let (stream, watcher, first) = loop {
                match self.reserve(&origin, version.id, start, &claim) {
                    Reserved::New(stream, watcher) => break (Some(stream), watcher, true),
                    Reserved::Shared(stream, watcher) => break (Some(stream), watcher, false),
                    Reserved::Soon(ending) => ending.cancelled().await,
                    Reserved::Busy(people) => {
                        busy = true;
                        watching.extend(people);
                        break (None, String::new(), false);
                    }
                }
            };
            let Some(stream) = stream else { continue };
            let chosen = Chosen {
                public: login.public,
                version: version.id,
                remote_id,
                address,
                others,
                request: &request,
                listener: Listener {
                    language: &person.language,
                    market: &person.market,
                    original: person.original,
                    spoken: spoken.as_deref(),
                },
                patience: if past || failed.contains(&version.id) || request.avoid.contains(&version.id) {
                    START_AGAIN
                } else if versions.is_empty() {
                    START_WITHIN
                } else {
                    START_SOON
                },
            };
            let known = self.state.lock().unwrap().media.keys().any(|(id, _)| *id == version.id);
            match self.start(&stream, watcher, first, chosen).await {
                Ok(Some(playing)) if replaced() => {
                    self.stop(&playing.id).await;
                    return Ok(Err(Refusal::Replaced));
                }
                Ok(Some(mut playing)) => {
                    let like = every.iter().filter(|v| supported(v) && kin(v, &version));
                    playing.quality = quality(&version);
                    playing.qualities = like.clone().map(quality).collect::<BTreeSet<_>>().into_iter().rev().collect();
                    playing.versions = like.filter(|v| quality(v) == playing.quality).map(|v| v.id).collect();
                    if origin.kind != Kind::Live && !complete(&playing.subtitles).contains(&person.language) {
                        // What was just learnt is in there.
                        let versions = self.store.seen_by(viewer).versions(&request.title)?;
                        let has = |v: &&Version| v.subtitles.as_ref().is_some_and(|s| s.contains(&person.language));
                        let others = versions.iter().filter(|v| playable(v) && is_other(v, &version)).filter(has);
                        let offered = others.filter(|v| playing.qualities.contains(&quality(v)));
                        playing.subtitles_in = offered.min_by_key(|v| picture(v, screen)).map(quality);
                    }
                    let film = playing.duration.filter(|_| origin.kind == Kind::Movie);
                    let id = version.id;
                    let media = stream.media.get().cloned().flatten();
                    if let Some(media) = media.filter(|_| origin.kind != Kind::Live) {
                        let store = self.store.clone();
                        // Nobody has to wait for this.
                        tokio::spawn(async move {
                            let saved = store.write(move |store| store.save_file(id, &media.technical, true)).await;
                            saved.unwrap_or_else(|e| eprintln!("remembering a file: {e:#}"));
                        });
                    }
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
                // Sources change the tracks of a channel at any time.
                Err(e) if e.is::<NoPicture>() && origin.kind == Kind::Live && self.forget(version.id, known) => {
                    sure += usize::from(version.doubt.is_none());
                    versions.push(version);
                }
                Err(e) => {
                    eprintln!("could not play {asked} from {}: {e:#}", origin.source);
                    unreachable += 1;
                    // A channel can work without being kept.
                    if !past {
                        self.state.lock().unwrap().failures.insert(version.id, Instant::now());
                    }
                    troubled.insert(origin.source_id);
                }
            }
            if first {
                self.end(&stream).await;
            }
            let give_up_after = if past { LOOK_WITHIN * 2 } else { GIVE_UP_AFTER };
            if unreachable == MOST_FAILURES || (unreachable > 0 && began.elapsed() > give_up_after) {
                break;
            }
        }
        // Better than nothing: the length can also be a mistake of the metadata.
        if let Some(version) = other_film {
            return Box::pin(self.play(viewer, Request { version: Some(version), ..request }, refresher)).await;
        }
        watching.sort();
        watching.dedup();
        Ok(Err(if unreachable > 0 && past {
            Refusal::NoReplay
        } else if unreachable > 0 {
            Refusal::Unreachable
        } else if busy {
            Refusal::Busy { watching }
        } else if unsupported {
            Refusal::Unsupported
        } else {
            Refusal::NotPlayable
        }))
    }

    /// Another version may have the subtitles that this one lacks. Sources do not
    /// say, so its file is opened, only once.
    async fn look_at_others(&self, stream: &Stream, chosen: &Chosen<'_>) {
        let rules = self.store.read().rules.clone();
        let began = Instant::now();
        for other in &chosen.others {
            let left = LOOK_AT_OTHERS_WITHIN.saturating_sub(began.elapsed());
            if left.is_zero() {
                break;
            }
            if self.state.lock().unwrap().looked_at.contains(&other.version) {
                continue;
            }
            let (line, url) = (new_id(), other.address.clone());
            let url: Address = Arc::new(move || url.clone());
            let address = self.relay.open(
                &line,
                (url, chosen.public),
                Sent::Film,
                Box::new(|| false),
                Arc::default(),
                Arc::default(),
            );
            let found = tokio::select! {
                found = look_at(&address, Start::Film(0), left, &rules, chosen.public) => found,
                () = stream.stop.cancelled() => Err(anyhow::anyhow!("not wanted any more")),
            };
            self.relay.close(&line).await;
            if stream.stop.is_cancelled() {
                break;
            }
            self.state.lock().unwrap().looked_at.insert(other.version);
            let media = match found {
                Ok(media) => media,
                Err(e) => {
                    eprintln!("could not look at another version: {e:#}");
                    continue;
                }
            };
            let (id, technical) = (other.version, media.technical.clone());
            let enough = complete(&media.subtitles).iter().any(|l| l == chosen.listener.language);
            self.state.lock().unwrap().media.insert((id, other.remote_id.clone()), media);
            let saved = self.store.write(move |store| store.save_file(id, &technical, true)).await;
            saved.unwrap_or_else(|e| eprintln!("remembering a file: {e:#}"));
            if enough {
                break;
            }
        }
    }

    /// Forgets the tracks of a version. Says whether they were `known` before it
    /// was started, and not only found out then.
    fn forget(&self, version: i64, known: bool) -> bool {
        self.state.lock().unwrap().media.retain(|(id, _), _| *id != version);
        known
    }

    async fn zone(&self, login: &Login) -> Result<TimeZone> {
        let known = self.state.lock().unwrap().zones.get(&login.url).cloned();
        if let Some(zone) = known {
            return Ok(zone);
        }
        let zone = Client::new(login.clone())?.zone().await?;
        self.state.lock().unwrap().zones.insert(login.url.clone(), zone.clone());
        Ok(zone)
    }

    /// Takes one of the source's streams, or joins people already watching the
    /// channel. Whoever asked is watching from then on, so that the stream does
    /// not end under them, and no other request takes the same screen.
    fn reserve(&self, origin: &Origin, version: i64, start: Start, who: &Claim) -> Reserved {
        let mut state = self.state.lock().unwrap();
        let names = |state: &State, uses: &dyn Fn(&Stream) -> bool| -> Vec<String> {
            let ours = state.viewers.values().filter(|v| v.account == who.account && uses(&v.stream));
            ours.map(|v| v.name.clone()).collect()
        };
        // What an account added is its own business.
        if let Some(screens) = who.screens.filter(|_| !origin.personal) {
            let ours = names(&state, &|s| !s.personal && !s.closed.is_cancelled());
            if ours.len() >= usize::from(screens) {
                return Reserved::Busy(ours);
            }
        }
        let watch = |state: &mut State, stream: &Arc<Stream>| {
            let viewer = new_id();
            let spectator = Spectator {
                stream: stream.clone(),
                account: who.account,
                name: who.name.to_owned(),
                player: who.player.to_owned(),
                seen: Instant::now(),
            };
            state.viewers.insert(viewer.clone(), spectator);
            viewer
        };
        let joins = |s: &&Arc<Stream>| {
            s.version == version && matches!((s.start, start), (Start::Live, Start::Live)) && !s.stop.is_cancelled()
        };
        let shared = state.streams.iter().filter(|s| !s.closed.is_cancelled()).find(joins).cloned();
        if let Some(stream) = shared {
            let viewer = watch(&mut state, &stream);
            return Reserved::Shared(stream, viewer);
        }
        let subscription = &origin.subscription;
        if state.used(subscription) >= usize::from(origin.streams) {
            let using = state.streams.iter().filter(|s| s.subscription == *subscription).map(|s| (&s.stop, &s.closed));
            let lent = || state.loans.iter().filter(|l| l.subscription == *subscription).map(|l| (&l.stop, &l.closed));
            if let Some((_, closed)) = using.chain(lent()).find(|(stop, _)| stop.is_cancelled()) {
                return Reserved::Soon(closed.clone());
            }
            if let Some((stop, closed)) = lent().next() {
                stop.cancel();
                return Reserved::Soon(closed.clone());
            }
            return Reserved::Busy(names(&state, &|s| s.subscription == *subscription));
        }
        let stream = Arc::new(Stream {
            source: origin.source.clone(),
            subscription: subscription.clone(),
            personal: origin.personal,
            version,
            start,
            folder: self.folder.path().join(new_id()),
            stop: CancellationToken::new(),
            closed: CancellationToken::new(),
            media: tokio::sync::OnceCell::new(),
            lost: Arc::default(),
            from: std::sync::OnceLock::new(),
            placed: tokio::sync::OnceCell::new(),
            watched: AtomicU32::new(0),
            furthest: AtomicU32::new(0),
        });
        state.streams.push(stream.clone());
        let viewer = watch(&mut state, &stream);
        Reserved::New(stream, viewer)
    }

    /// A stream that nobody needs now, until someone does.
    pub fn lend(&self, origin: &Origin) -> Option<Loan> {
        let mut state = self.state.lock().unwrap();
        let lately = state.left.get(&origin.subscription).is_some_and(|left| left.elapsed() < LENT_AFTER);
        if lately || state.used(&origin.subscription) >= usize::from(origin.streams) {
            return None;
        }
        let loan = Loan { stop: CancellationToken::new(), closed: CancellationToken::new() };
        let (stop, closed) = (loan.stop.clone(), loan.closed.clone());
        state.loans.push(Lent { subscription: origin.subscription.clone(), stop, closed });
        Some(loan)
    }

    /// Nothing if the device cannot show it.
    async fn start(
        &self,
        stream: &Arc<Stream>,
        viewer: String,
        first: bool,
        chosen: Chosen<'_>,
    ) -> Result<Option<Playing>> {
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
            let place = async || {
                let beginning = beginning(&stream.folder).await?;
                let picture = beginning.picture - beginning.playlist;
                anyhow::Ok(match stream.from.get() {
                    Some((shown, start)) => (shown - picture, start - shown + picture),
                    None => (beginning.playlist, picture),
                })
            };
            let at = match stream.start {
                Start::Live => None,
                Start::Past(_) | Start::Film(_) => Some(*stream.placed.get_or_try_init(place).await?),
            };
            Ok(media.map(|m| (m, at)))
        };
        match started.await {
            Ok(Some((media, at))) => {
                let audio_playing = chosen.audio(&media);
                let sound = media.audio.iter().find(|t| Some(t.index) == audio_playing);
                Ok(Some(Playing {
                    address: format!("/api/stream/{viewer}/{PLAYLIST}"),
                    id: viewer,
                    version: chosen.version,
                    at: at.map(|(at, _)| at),
                    from: at.map_or(0.0, |(_, from)| from),
                    delay: self.state.lock().unwrap().clocks.delay(chosen.version),
                    duration: media.duration,
                    quality: Quality::Sd,
                    qualities: Vec::new(),
                    versions: Vec::new(),
                    subtitles_suggested: chosen.listener.subtitles(&media.subtitles, sound),
                    audio: media.audio,
                    audio_playing,
                    subtitles: media.subtitles,
                    subtitles_in: None,
                }))
            }
            refused => {
                self.state.lock().unwrap().viewers.remove(&viewer);
                refused.map(|_| None)
            }
        }
    }

    /// Finds where to read: the name of the line to the source, its address, and
    /// where the stream starts in what comes. Sources miss minutes now and then:
    /// who goes back gets what is before them, and the others what follows.
    async fn open(&self, stream: &Arc<Stream>, chosen: &Chosen<'_>) -> Result<(String, String, Start)> {
        let mut start = stream.start;
        let (mut corrected, mut silent) = (false, 0);
        let mut further = MINUTES_FURTHER.into_iter();
        loop {
            let line = new_id();
            let sent = match start {
                Start::Live => Sent::Channel,
                Start::Past(cut) => Sent::Recording { until: cut.end() },
                Start::Film(_) => Sent::Film,
            };
            let clock: Arc<Mutex<Clock>> = Arc::default();
            if let Start::Live = start {
                self.state.lock().unwrap().clocks.goes_live(chosen.version, clock.clone());
            }
            let from = (chosen.address)(start);
            let address =
                self.relay.open(&line, (from, chosen.public), sent, stream.enough(), stream.lost.clone(), clock);
            let (Start::Past(cut), Some(asked)) = (start, chosen.request.at) else { return Ok((line, address, start)) };
            let kept = tokio::select! {
                kept = tokio::time::timeout(LOOK_WITHIN, self.relay.look(&line)) => kept.unwrap_or_else(|_| {
                    // Some say so, others say nothing.
                    silent += 1;
                    anyhow::ensure!(silent < 2, "the source is silent");
                    Ok(None)
                }),
                () = stream.stop.cancelled() => Err(anyhow::anyhow!("not wanted any more")),
            };
            let kept = match kept {
                Ok(kept) => kept,
                Err(e) => {
                    self.relay.close(&line).await;
                    return Err(e);
                }
            };
            let first = kept.as_ref().and_then(|kept| kept.first);
            let (file, later) = {
                let clocks = &mut self.state.lock().unwrap().clocks;
                let file = kept.map(|_| clocks.start_of(chosen.version, cut.file, first));
                // Live was not when the player believed.
                let later = chosen.request.delay.and_then(|believed| Some(clocks.delay(chosen.version)? - believed));
                (file, later.unwrap_or(0.0))
            };
            let wished = asked as f64 - later;
            let before = chosen.request.before.map(|before| before - later);
            let right = Cut::at(wished as i64);
            if right.file != cut.file && !corrected {
                corrected = true;
                self.relay.close(&line).await;
                start = Start::Past(right);
                continue;
            }
            corrected = true;
            let is_before = |moment: f64| before.is_none_or(|before| moment < before - 1.0);
            let found = match file.filter(|file| is_before(*file)) {
                Some(file) => {
                    // Before what is missing: from the start of the last minute there is.
                    let wished = if cut.file == right.file { Cut::soon(file, wished) } else { file };
                    let found = self.find(stream, chosen, &line, first.map(|first| (first, wished - file))).await;
                    match found {
                        Ok(found) => found.map(|(picture, start)| (file + picture, file + start)),
                        Err(e) => {
                            self.relay.close(&line).await;
                            return Err(e);
                        }
                    }
                }
                None => None,
            };
            let Some(found) = found.filter(|(_, start)| is_before(*start)) else {
                self.relay.close(&line).await;
                // A few seconds back from live must not become a quarter of an hour.
                let step = further.next().filter(|step| *step <= 4 || wished < (now() - LATELY) as f64);
                let step = step.context("nothing was kept there")? * 60;
                let file = cut.file + if before.is_some() { -step } else { step };
                anyhow::ensure!(file < now(), "nothing was kept since");
                start = Start::Past(Cut { file });
                continue;
            };
            let _ = stream.from.set(found);
            return Ok((line, address, start));
        }
    }

    /// Finds the whole picture to start with for a moment of a recording, both
    /// counted from its start. `first` is what its clock says there: without one,
    /// it is watched from its start.
    async fn find(
        &self,
        stream: &Stream,
        chosen: &Chosen<'_>,
        line: &str,
        wished: Option<(f64, f64)>,
    ) -> Result<Option<(f64, f64)>> {
        let Some((first, after)) = wished else { return Ok(Some((0.0, 0.0))) };
        let wanted = Wanted { time: first + after, back: chosen.request.before.is_some() };
        let found = tokio::select! {
            found = tokio::time::timeout(chosen.patience, self.relay.start_at(line, wanted)) => found,
            () = stream.stop.cancelled() => anyhow::bail!("not wanted any more"),
        };
        let found = found.context("the source is too slow")??;
        Ok(found.map(|found| (since(first, found.picture), since(first, found.start))))
    }

    /// Looks at the file, then starts repackaging it.
    async fn launch(&self, stream: &Arc<Stream>, chosen: &Chosen<'_>) -> Result<Option<Media>> {
        std::fs::create_dir_all(&stream.folder)?;
        let failed = |_: &anyhow::Error| {
            stream.stop.cancel();
            stream.closed.cancel();
        };
        let (mut line, mut address, start) = self.open(stream, chosen).await.inspect_err(failed)?;
        // Any past moment is like the others of the channel.
        let key = (chosen.version, format!("{}{}", chosen.remote_id, if stream.past() { " again" } else { "" }));
        let known = self.state.lock().unwrap().media.get(&key).cloned();
        let rules = self.store.read().rules.clone();
        let media = match known {
            Some(media) => Ok(media),
            None => tokio::select! {
                media = look_at(&address, start, chosen.patience, &rules, chosen.public) => media,
                () = stream.stop.cancelled() => Err(anyhow::anyhow!("not wanted any more")),
            },
        };
        if let Ok(media) = &media
            && chosen.request.codecs.contains(&media.codec)
            && chosen.lacks_subtitles(media)
        {
            // One connection at a time.
            self.relay.close(&line).await;
            self.look_at_others(stream, chosen).await;
            (line, address, _) = self.open(stream, chosen).await.inspect_err(failed)?;
        }
        let command = match &media {
            Ok(media) if chosen.request.codecs.contains(&media.codec) => {
                self.state.lock().unwrap().media.insert(key, media.clone());
                Some(repackage(&address, start, media, chosen.audio(media), &stream.folder, chosen.public))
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
                if !stream.past() {
                    self.state.lock().unwrap().failures.insert(stream.version, Instant::now());
                }
                // Free for the next one.
                stream.stop.cancel();
            }
            return list.map(String::into_bytes);
        }
        if let Some(number) = part_number(name) {
            stream.watched.store(number, Ordering::Relaxed);
            stream.furthest.fetch_max(number, Ordering::Relaxed);
        }
        if let Some(file) = subtitles::File::named(name) {
            return stream.subtitles(file).await.map(String::into_bytes);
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
        self.state.lock().unwrap().left.insert(stream.subscription.clone(), Instant::now());
        let _ = tokio::fs::remove_dir_all(&stream.folder).await;
    }
}

/// A version of another quality, whose subtitles nobody knows.
struct Other {
    version: i64,
    remote_id: String,
    address: String,
}

struct Chosen<'a> {
    /// `Login::public`.
    public: bool,
    version: i64,
    remote_id: String,
    address: Box<dyn Fn(Start) -> Address + Send + Sync>,
    others: Vec<Other>,
    request: &'a Request,
    listener: Listener<'a>,
    /// How long to wait for a picture.
    patience: Duration,
}

impl Chosen<'_> {
    fn audio(&self, media: &Media) -> Option<usize> {
        let asked = media.audio.iter().find(|t| Some(t.index) == self.request.audio).map(|t| t.index);
        asked.or_else(|| self.listener.sound(&media.audio, self.request.sound.as_deref()))
    }

    /// Whether this person hears another language than theirs and cannot read
    /// everything that is said.
    fn lacks_subtitles(&self, media: &Media) -> bool {
        let sound = self.audio(media);
        let heard = media.audio.iter().find(|t| Some(t.index) == sound).and_then(|t| t.language.as_deref());
        let own = self.listener.language;
        !self.others.is_empty()
            && heard.is_some_and(|l| l != own)
            && !complete(&media.subtitles).iter().any(|l| l == own)
    }
}

async fn wait_for_picture(stream: &Stream, patience: Duration) -> Result<()> {
    let playlist = stream.folder.join(PLAYLIST);
    let ready = async {
        while !playlist.exists() {
            if stream.closed.is_cancelled() && !playlist.exists() {
                return Err(NoPicture.into());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Ok(())
    };
    tokio::time::timeout(patience, ready).await.context("no picture in time")?
}
