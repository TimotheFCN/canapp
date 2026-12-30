//! The files on their way to a device. They come at the lowest priority: a
//! source's stream is only used while nobody watches, and what was received
//! stays there for the next time.
//!
//! Each has a folder. `<size>.part` is what came from the source, and
//! `film.mp4` what the device gets: once it is there, all is done. So nothing
//! has to be remembered when the server stops.

use crate::catalogue::Shared;
use crate::downloads::{Download, DownloadState, Wanted};
use crate::playback::ffmpeg::{Start, look_at, whole};
use crate::playback::relay::SETTLE;
use crate::playback::tracks::Track;
use crate::playback::{Loan, Players};
use crate::sources::reach::Clients;
use anyhow::{Context, Result, bail};
use reqwest::{StatusCode, header};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

pub const FILM: &str = "film.mp4";
const CONTENTS: &str = "contents.json";
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// A disk without any room stops everything else on the machine.
const LEFT_FREE: u64 = 5 << 30;
/// After each failure in a row. Then only if someone asks again.
const TRY_AGAIN: [Duration; 4] =
    [Duration::from_secs(20), Duration::from_secs(120), Duration::from_secs(900), Duration::from_secs(3600)];
/// The first failures are not worth telling.
const TELL_AFTER: usize = 2;

/// What is in a film, in the order of its file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contents {
    pub duration: Option<u32>,
    pub audio: Vec<Track>,
    pub subtitles: Vec<Track>,
}

struct Job {
    subscription: String,
    state: DownloadState,
    share: f64,
    size: Option<u64>,
    stop: CancellationToken,
}

struct Failure {
    state: DownloadState,
    count: usize,
    /// Nothing: not by itself.
    again: Option<Instant>,
}

#[derive(Default)]
struct State {
    jobs: HashMap<String, Job>,
    failures: HashMap<String, Failure>,
}

pub struct Copies {
    store: Shared,
    players: Arc<Players>,
    http: Clients,
    folder: PathBuf,
    state: Mutex<State>,
}

/// There is no room for a file.
#[derive(Debug)]
struct Full;

impl std::fmt::Display for Full {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the disk is full")
    }
}

impl std::error::Error for Full {}

/// It would fail again.
#[derive(Debug)]
struct Useless;

impl std::fmt::Display for Useless {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the file cannot be used")
    }
}

impl std::error::Error for Useless {}

/// What came of a file, and the size it will have, if the source says.
struct Part {
    path: PathBuf,
    size: Option<u64>,
    received: u64,
}

impl Part {
    fn new(folder: &Path, size: Option<u64>) -> Part {
        let path = folder.join(format!("{}.part", size.unwrap_or(0)));
        Part { path, size, received: 0 }
    }

    fn find(folder: &Path) -> Option<Part> {
        std::fs::read_dir(folder).ok()?.flatten().find_map(|file| {
            let size = file.file_name().to_str()?.strip_suffix(".part")?.parse().ok()?;
            let received = file.metadata().ok()?.len();
            Some(Part { path: file.path(), size: (size > 0).then_some(size), received })
        })
    }

    fn is_whole(&self) -> bool {
        self.size == Some(self.received)
    }

    fn share(&self) -> f64 {
        self.size.map_or(0.0, |size| self.received as f64 / size as f64)
    }
}

impl Copies {
    pub fn new(store: Shared, players: Arc<Players>) -> Result<Arc<Copies>> {
        let folder = store.read().folder_for("downloads")?;
        let http = Clients::new(|client| {
            client
                .user_agent("Canapp")
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(20))
                // An idle connection would still be counted.
                .pool_max_idle_per_host(0)
                .no_gzip()
        })?;
        let copies = Arc::new(Copies { store, players, http, folder, state: Mutex::default() });
        let weak = Arc::downgrade(&copies);
        tokio::spawn(async move {
            while let Some(copies) = weak.upgrade() {
                if let Err(e) = copies.go_on().await {
                    eprintln!("downloads: {e:#}");
                }
                drop(copies);
                tokio::time::sleep(LOOK_EVERY).await;
            }
        });
        Ok(copies)
    }

    /// Where the file of a download is, once a device can copy it.
    pub fn ready(&self, key: &str) -> Option<PathBuf> {
        let film = self.folder.join(key).join(FILM);
        film.exists().then_some(film)
    }

    pub fn contents(&self, key: &str) -> Result<Contents> {
        Ok(serde_json::from_slice(&std::fs::read(self.folder.join(key).join(CONTENTS))?)?)
    }

    /// Says how far the server is with it.
    pub fn describe(&self, mut download: Download, key: &str) -> Download {
        if download.state == DownloadState::Received {
            return download;
        }
        if let Some(film) = self.ready(key) {
            let size = film.metadata().ok().map(|file| file.len());
            return Download { state: DownloadState::Ready, share: 1.0, size, ..download };
        }
        let state = self.state.lock().unwrap();
        if let Some(job) = state.jobs.get(key) {
            return Download { state: job.state, share: job.share, size: job.size, ..download };
        }
        if let Some(part) = Part::find(&self.folder.join(key)) {
            (download.share, download.size) = (part.share(), part.size);
        }
        if let Some(failure) = state.failures.get(key).filter(|f| f.count >= TELL_AFTER || f.again.is_none()) {
            download.state = failure.state;
        }
        download
    }

    /// Someone asks for it again: earlier failures do not count.
    pub fn retry(&self, key: &str) {
        self.state.lock().unwrap().failures.remove(key);
    }

    /// Starts what can be started, and removes what nobody wants any more.
    async fn go_on(self: &Arc<Self>) -> Result<()> {
        let wanted = self.store.read().files_wanted()?;
        let keys: HashSet<&str> = wanted.iter().map(|w| w.key.as_str()).collect();
        let fetching: HashSet<String> = {
            let mut state = self.state.lock().unwrap();
            state.failures.retain(|key, _| keys.contains(key.as_str()));
            state.jobs.iter().filter(|(key, _)| !keys.contains(key.as_str())).for_each(|(_, job)| job.stop.cancel());
            let fetching = state.jobs.values().filter(|job| job.state == DownloadState::Fetching);
            fetching.map(|job| job.subscription.clone()).collect()
        };
        for folder in std::fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let key = folder.file_name().to_string_lossy().into_owned();
            if !keys.contains(key.as_str()) && !self.state.lock().unwrap().jobs.contains_key(&key) {
                std::fs::remove_dir_all(folder.path())?;
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let mut busy = fetching;
        for wanted in wanted {
            let waits = {
                let state = self.state.lock().unwrap();
                let failed = state.failures.get(&wanted.key);
                state.jobs.contains_key(&wanted.key)
                    || failed.is_some_and(|f| f.again.is_none_or(|again| again > Instant::now()))
            };
            if waits || self.ready(&wanted.key).is_some() {
                continue;
            }
            let whole = Part::find(&self.folder.join(&wanted.key)).is_some_and(|part| part.is_whole());
            let loan = if whole {
                None
            } else {
                // Two at a time would only make both come later.
                if busy.contains(&wanted.origin.subscription) {
                    continue;
                }
                let Some(loan) = self.players.lend(&wanted.origin) else { continue };
                busy.insert(wanted.origin.subscription.clone());
                Some(loan)
            };
            let job = Job {
                subscription: wanted.origin.subscription.clone(),
                state: if whole { DownloadState::Preparing } else { DownloadState::Fetching },
                share: 0.0,
                size: None,
                stop: CancellationToken::new(),
            };
            let stop = job.stop.clone();
            self.state.lock().unwrap().jobs.insert(wanted.key.clone(), job);
            tokio::spawn(self.clone().get(wanted, loan, stop));
        }
        Ok(())
    }

    async fn get(self: Arc<Self>, wanted: Wanted, loan: Option<Loan>, stop: CancellationToken) {
        let folder = self.folder.join(&wanted.key);
        let before = Part::find(&folder).map_or(0, |part| part.received);
        let done = async {
            if let Some(loan) = loan
                && !self.fetch(&wanted, &folder, loan, &stop).await?
            {
                return Ok(());
            }
            if let Some(job) = self.state.lock().unwrap().jobs.get_mut(&wanted.key) {
                job.state = DownloadState::Preparing;
                job.share = 1.0;
            }
            tokio::select! {
                done = self.prepare(&wanted, &folder) => done,
                () = stop.cancelled() => Ok(()),
            }
        };
        let done = done.await;
        let moved = Part::find(&folder).is_some_and(|part| part.received > before);
        let mut state = self.state.lock().unwrap();
        state.jobs.remove(&wanted.key);
        let Err(e) = done else { return };
        eprintln!("downloading from {}: {e:#}", wanted.origin.source);
        let count = state.failures.get(&wanted.key).filter(|_| !moved).map_or(0, |f| f.count);
        let failure = if e.is::<Full>() {
            Failure { state: DownloadState::Full, count: TELL_AFTER, again: Some(Instant::now() + TRY_AGAIN[1]) }
        } else {
            let again = TRY_AGAIN.get(count).filter(|_| !e.is::<Useless>()).map(|wait| Instant::now() + *wait);
            Failure { state: DownloadState::Unavailable, count: count + 1, again }
        };
        state.failures.insert(wanted.key, failure);
    }

    /// Gets the rest of a file, then gives the stream back. False if it had to stop before the end.
    async fn fetch(&self, wanted: &Wanted, folder: &Path, loan: Loan, stop: &CancellationToken) -> Result<bool> {
        std::fs::create_dir_all(folder)?;
        let origin = &wanted.origin;
        let login = origin.login.as_ref().context("the source has no login")?;
        let url = login.stream(origin.kind, &origin.remote_id, origin.extension.as_deref())?;
        let known = Part::find(folder);
        let mut request = self.http.of(login.public).get(url);
        if let Some(part) = known.as_ref().filter(|part| part.size.is_some()) {
            request = request.header(header::RANGE, format!("bytes={}-", part.received));
        }
        let sent = tokio::select! {
            sent = request.send() => Some(sent),
            () = loan.stop.cancelled() => None,
            () = stop.cancelled() => None,
        };
        let received = match sent {
            Some(Ok(answer)) => self.receive(wanted, folder, known, answer, &loan, stop).await,
            Some(Err(e)) => Err(e.without_url().into()),
            None => Ok(false),
        };
        tokio::time::sleep(SETTLE).await;
        received
    }

    async fn receive(
        &self,
        wanted: &Wanted,
        folder: &Path,
        known: Option<Part>,
        mut answer: reqwest::Response,
        loan: &Loan,
        stop: &CancellationToken,
    ) -> Result<bool> {
        let status = answer.status();
        // It changed, and what is there is of no use.
        let restart = status == StatusCode::RANGE_NOT_SATISFIABLE;
        if !status.is_success() && !restart {
            bail!("the source answered {status}");
        }
        // "bytes 100-199/200"
        let span = answer.headers().get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok());
        let total = span.and_then(|span| span.rsplit_once('/')?.1.parse().ok());
        let goes_on = status == StatusCode::PARTIAL_CONTENT && known.as_ref().is_some_and(|part| part.size == total);
        let mut part = match known {
            Some(part) if goes_on => part,
            known => {
                if let Some(old) = known {
                    std::fs::remove_file(old.path)?;
                }
                if status != StatusCode::OK {
                    bail!("the source has another file now");
                }
                Part::new(folder, answer.content_length())
            }
        };
        if let Some(size) = part.size {
            // What a device gets is written while this is still there.
            let needed = 2 * size - part.received;
            if free(folder)? < needed + LEFT_FREE {
                return Err(Full.into());
            }
        }
        let file = tokio::fs::OpenOptions::new().create(true).append(true).open(&part.path).await?;
        let mut file = tokio::io::BufWriter::with_capacity(1 << 20, file);
        let ended = loop {
            let bytes = tokio::select! {
                bytes = answer.chunk() => bytes,
                () = loan.stop.cancelled() => break Ok(false),
                () = stop.cancelled() => break Ok(false),
            };
            match bytes {
                Ok(Some(bytes)) => {
                    file.write_all(&bytes).await?;
                    part.received += bytes.len() as u64;
                    if let Some(job) = self.state.lock().unwrap().jobs.get_mut(&wanted.key) {
                        (job.share, job.size) = (part.share(), part.size);
                    }
                }
                Ok(None) => break Ok(true),
                Err(e) => break Err(e.without_url().into()),
            }
        };
        file.flush().await?;
        if let Ok(true) = ended {
            match part.size {
                Some(_) if !part.is_whole() => bail!("the source hung up"),
                Some(_) => {}
                // The end tells the size.
                None => std::fs::rename(&part.path, Part::new(folder, Some(part.received)).path)?,
            }
        }
        ended
    }

    /// Makes what the device gets.
    async fn prepare(&self, wanted: &Wanted, folder: &Path) -> Result<()> {
        let part = Part::find(folder).context("nothing was received")?;
        let public = wanted.origin.login.as_ref().is_none_or(|login| login.public);
        let made = async {
            let rules = self.store.read().rules.clone();
            let path = part.path.to_str().context("a folder with a strange name")?;
            let media = look_at(path, Start::Film(0), Duration::from_secs(60), &rules, public).await?;
            let unfinished = folder.join("unfinished.mp4");
            let status = whole(&part.path, &media, &unfinished, public).status().await.context("starting ffmpeg")?;
            if !status.success() {
                bail!("ffmpeg stopped: {status}");
            }
            let contents = Contents { duration: media.duration, audio: media.audio, subtitles: media.subtitles };
            std::fs::write(folder.join(CONTENTS), serde_json::to_vec(&contents)?)?;
            std::fs::rename(unfinished, folder.join(FILM))?;
            anyhow::Ok(media.technical)
        };
        let technical = match made.await {
            Ok(technical) => technical,
            Err(e) if free(folder)? < LEFT_FREE => return Err(e.context(Full)),
            Err(e) => {
                std::fs::remove_file(&part.path)?;
                return Err(e.context(Useless));
            }
        };
        std::fs::remove_file(&part.path)?;
        let version = wanted.version;
        // It may have left the catalogue meanwhile.
        if self.store.read().origin(version)?.is_some() {
            self.store.write(move |store| store.save_file(version, &technical, true)).await?;
        }
        Ok(())
    }
}

/// How many bytes can still be written there.
fn free(folder: &Path) -> Result<u64> {
    let disk = rustix::fs::statvfs(folder)?;
    Ok(disk.f_bavail * disk.f_frsize)
}
