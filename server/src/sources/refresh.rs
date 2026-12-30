//! Keeping the catalogue and the guide up to date.

use crate::catalogue::Shared;
use crate::metadata::Metadata;
use crate::sources::Unasked;
use crate::sources::xmltv;
use crate::sources::xtream::Client;
use crate::store::{Viewer, now};
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Seek};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::watch;

const HOUR: i64 = 3600;
/// Catalogues change about once a day.
const EVERY: i64 = 12 * HOUR;
/// Questions one source gets at the same time. Each takes it more than a second,
/// and a series can have many versions.
const AT_ONCE: usize = 4;
const ASK_PATIENCE: Duration = Duration::from_secs(20);
/// Long enough not to insist, short enough for someone who tries again.
const ASK_AFTER_FAILURE: Duration = Duration::from_secs(5);
/// Sources that do not know the past are not asked every time.
const ASK_PAST_AGAIN: Duration = Duration::from_secs(600);

/// The versions to ask one source about.
#[derive(Default)]
struct Line {
    /// The next one is the last.
    waiting: Vec<i64>,
    askers: usize,
}

#[derive(Default)]
struct Desk {
    /// By source.
    lines: HashMap<i64, Line>,
    asking: HashSet<i64>,
    failed: HashMap<i64, Instant>,
}

impl Desk {
    /// What to ask a source now. Without anything, whoever asks goes home.
    fn next(&mut self, source: i64) -> Option<i64> {
        let line = self.lines.get_mut(&source)?;
        let version = line.waiting.pop();
        match version {
            Some(version) => self.asking.insert(version),
            None => {
                line.askers -= 1;
                false
            }
        };
        version
    }

    fn has(&self, u: &Unasked) -> bool {
        self.asking.contains(&u.version) || self.lines.get(&u.source).is_some_and(|l| l.waiting.contains(&u.version))
    }
}

#[derive(Clone)]
pub struct Refresher {
    store: Shared,
    metadata: Metadata,
    running: Arc<Mutex<HashSet<i64>>>,
    /// When a source was asked for the past of a guide.
    past: Arc<Mutex<HashMap<(i64, String), Instant>>>,
    desk: Arc<Mutex<Desk>>,
    /// Changes with each answer about a title.
    answers: Arc<watch::Sender<u64>>,
}

impl Refresher {
    pub fn new(store: Shared, metadata: Metadata) -> Refresher {
        Refresher {
            store,
            metadata,
            running: Arc::default(),
            past: Arc::default(),
            desk: Arc::default(),
            answers: Arc::new(watch::Sender::new(0)),
        }
    }

    pub fn is_running(&self, source: i64) -> bool {
        self.running.lock().unwrap().contains(&source)
    }

    /// Refreshes a source, unless that is already happening. A failure is
    /// kept with the source, whose previous catalogue stays.
    pub async fn refresh(&self, source: i64) {
        if !self.running.lock().unwrap().insert(source) {
            return;
        }
        if let Err(e) = refresh(&self.store, source).await {
            eprintln!("refreshing source {source}: {e:#}");
            let error = format!("{e:#}");
            let _ = self.store.write(move |store| store.source_failed(source, &error)).await;
        }
        self.running.lock().unwrap().remove(&source);
        // A new guide only knows yesterday.
        self.past.lock().unwrap().clear();
        self.metadata.wake();
    }

    pub async fn keep_fresh(self) {
        loop {
            let sources = self.store.read().stale_sources(now() - EVERY).unwrap_or_default();
            for source in sources {
                self.refresh(source).await;
            }
            tokio::time::sleep(Duration::from_secs(HOUR as u64)).await;
        }
    }

    /// Asks the sources of a person about one film or series, if they were not
    /// lately. The answers come one by one, in the background.
    pub fn ask_about(&self, viewer: Viewer, title_id: &str) -> Result<()> {
        let unasked = self.store.seen_by(viewer).unasked(title_id)?;
        let mut idle = Vec::new();
        {
            let mut desk = self.desk.lock().unwrap();
            desk.failed.retain(|_, since| since.elapsed() < ASK_AFTER_FAILURE);
            // The last one in is the first one asked: someone waits for it.
            for u in unasked.into_iter().rev() {
                if desk.failed.contains_key(&u.version) || desk.asking.contains(&u.version) {
                    continue;
                }
                let line = desk.lines.entry(u.source).or_default();
                line.waiting.retain(|v| *v != u.version);
                line.waiting.push(u.version);
                if line.askers < AT_ONCE {
                    line.askers += 1;
                    idle.push(u.source);
                }
            }
        }
        for source in idle {
            tokio::spawn(self.clone().ask_the_waiting(source));
        }
        Ok(())
    }

    async fn ask_the_waiting(self, source: i64) {
        loop {
            // Not in the condition of the loop, which would keep the lock.
            let next = self.desk.lock().unwrap().next(source);
            let Some(version) = next else { return };
            let answered = tokio::time::timeout(ASK_PATIENCE, self.ask(version)).await;
            let answered = answered.unwrap_or_else(|_| Err(anyhow::anyhow!("no answer in time")));
            {
                let mut desk = self.desk.lock().unwrap();
                desk.asking.remove(&version);
                if let Err(e) = answered {
                    eprintln!("asking source {source} about {version}: {e:#}");
                    desk.failed.insert(version, Instant::now());
                }
            }
            self.answers.send_modify(|count| *count += 1);
        }
    }

    async fn ask(&self, version: i64) -> Result<()> {
        let origin = self.store.read().origin(version)?;
        let Some((login, kind, remote_id)) = origin.and_then(|o| Some((o.login?, o.kind, o.remote_id))) else {
            return Ok(());
        };
        let about = Client::new(login)?.about(kind, &remote_id).await?;
        self.store.write(move |store| store.save_answer(version, &about)).await
    }

    /// Whether more answers about this title are on their way. Those that would
    /// only bring something newer may not count.
    pub fn is_asking(&self, viewer: Viewer, title_id: &str, also_newer: bool) -> Result<bool> {
        let unasked = self.store.seen_by(viewer).unasked(title_id)?;
        let desk = self.desk.lock().unwrap();
        Ok(unasked.iter().any(|u| (u.never || also_newer) && desk.has(u)))
    }

    /// Waits until something is known about a title, or will not be.
    pub async fn first_answer(&self, viewer: Viewer, title_id: &str) -> Result<()> {
        let answered = || self.store.seen_by(viewer).is_answered(title_id);
        self.answers_until(|| Ok(answered()? || !self.is_asking(viewer, title_id, false)?)).await
    }

    /// Waits until every source said something about a title, but not for long.
    pub async fn every_answer(&self, viewer: Viewer, title_id: &str, patience: Duration) -> Result<()> {
        let all = self.answers_until(|| Ok(!self.is_asking(viewer, title_id, false)?));
        tokio::time::timeout(patience, all).await.unwrap_or(Ok(()))
    }

    async fn answers_until(&self, enough: impl Fn() -> Result<bool>) -> Result<()> {
        let mut answers = self.answers.subscribe();
        while !enough()? {
            answers.changed().await?;
        }
        Ok(())
    }

    /// Completes the past programmes of a channel that can be watched again.
    pub async fn ask_past(&self, viewer: Viewer, title_id: &str) -> Result<()> {
        let unknown = self.store.seen_by(viewer).unknown_past(title_id)?;
        let Some((guide, source)) = unknown else { return Ok(()) };
        {
            let mut past = self.past.lock().unwrap();
            past.retain(|_, asked| asked.elapsed() < ASK_PAST_AGAIN);
            if past.insert((source, guide.clone()), Instant::now()).is_some() {
                return Ok(());
            }
        }
        let mut versions = self.store.seen_by(viewer).versions(title_id)?;
        // What a person's own source says is not for those who share another.
        versions.retain(|v| v.source_id == source || !v.personal);
        let Some(version) = versions.iter().max_by_key(|v| v.catchup_days) else { return Ok(()) };
        let Some(origin) = self.store.read().origin(version.id)? else { return Ok(()) };
        let Some(login) = origin.login else { return Ok(()) };
        let programmes = Client::new(login)?.programmes(&origin.remote_id, &guide).await?;
        self.store.write(move |store| store.set_past(&guide, source, &programmes)).await
    }
}

async fn refresh(store: &Shared, source: i64) -> Result<()> {
    let login = store.read().login(source)?.context("this source cannot be refreshed")?;
    let client = Client::new(login)?;
    let entries = client.catalogue().await?;
    store.write(move |store| store.import_into(source, &entries, false)).await?;

    let mut file = tempfile::tempfile()?;
    client.guide(&mut file).await?;
    let wanted = store.read().guides()?;
    let read = move || {
        file.rewind()?;
        xmltv::read(BufReader::new(file), &wanted, now() - 24 * HOUR)
    };
    let programmes = tokio::task::spawn_blocking(read).await??;
    store.write(move |store| store.set_guide(source, &programmes)).await
}
