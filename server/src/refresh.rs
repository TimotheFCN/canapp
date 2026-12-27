//! Keeping the catalogue and the guide up to date.

use crate::catalogue::Shared;
use crate::entry::Kind;
use crate::metadata::Metadata;
use crate::store::{Viewer, now};
use crate::xmltv;
use crate::xtream::Client;
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Seek};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HOUR: i64 = 3600;
/// Catalogues change about once a day.
const EVERY: i64 = 12 * HOUR;
const ASK_AGAIN: i64 = 24 * HOUR;
/// Sources that do not know the past are not asked every time.
const ASK_PAST_AGAIN: Duration = Duration::from_secs(600);

#[derive(Clone)]
pub struct Refresher {
    store: Shared,
    metadata: Metadata,
    running: Arc<Mutex<HashSet<String>>>,
    /// When the past of a channel was asked for.
    past: Arc<Mutex<HashMap<String, Instant>>>,
}

impl Refresher {
    pub fn new(store: Shared, metadata: Metadata) -> Refresher {
        Refresher { store, metadata, running: Arc::default(), past: Arc::default() }
    }

    pub fn is_running(&self, source: &str) -> bool {
        self.running.lock().unwrap().contains(source)
    }

    /// Refreshes a source, unless that is already happening. A failure is
    /// kept with the source, whose previous catalogue stays.
    pub async fn refresh(&self, source: &str) {
        if !self.running.lock().unwrap().insert(source.to_owned()) {
            return;
        }
        if let Err(e) = refresh(&self.store, source).await {
            eprintln!("refreshing {source}: {e:#}");
            let (name, error) = (source.to_owned(), format!("{e:#}"));
            let _ = self.store.write(move |store| store.source_failed(&name, &error)).await;
        }
        self.running.lock().unwrap().remove(source);
        // A new guide only knows yesterday.
        self.past.lock().unwrap().clear();
        self.metadata.wake();
    }

    pub async fn keep_fresh(self) {
        loop {
            let sources = self.store.read().sources().unwrap_or_default();
            for s in sources.iter().filter(|s| s.playable && s.refreshed.unwrap_or(0) < now() - EVERY) {
                self.refresh(&s.name).await;
            }
            tokio::time::sleep(Duration::from_secs(HOUR as u64)).await;
        }
    }

    /// Asks the sources of a person about one film or series, if they were not
    /// lately.
    pub async fn ask_about(&self, viewer: Viewer, title_id: &str) -> Result<()> {
        let unasked = self.store.seen_by(viewer).unasked(title_id, now() - ASK_AGAIN)?;
        for version in unasked {
            let origin = self.store.read().origin(version)?;
            let Some((login, kind, remote_id)) = origin.and_then(|o| Some((o.login?, o.kind, o.remote_id))) else {
                continue;
            };
            let (details, episodes) = Client::new(login)?.about(kind, &remote_id).await?;
            self.store.write(move |store| store.save_answer(version, &details, &episodes)).await?;
            // One answer is enough for a film; versions of a series can have
            // different episodes.
            if kind == Kind::Movie {
                break;
            }
        }
        Ok(())
    }

    /// Completes the past programmes of a channel that can be watched again.
    pub async fn ask_past(&self, viewer: Viewer, title_id: &str) -> Result<()> {
        let Some(guide) = self.store.seen_by(viewer).unknown_past(title_id)? else { return Ok(()) };
        {
            let mut past = self.past.lock().unwrap();
            past.retain(|_, asked| asked.elapsed() < ASK_PAST_AGAIN);
            if past.insert(guide.clone(), Instant::now()).is_some() {
                return Ok(());
            }
        }
        let versions = self.store.seen_by(viewer).versions(title_id)?;
        let Some(version) = versions.iter().max_by_key(|v| v.catchup_days) else { return Ok(()) };
        let Some(origin) = self.store.read().origin(version.id)? else { return Ok(()) };
        let Some(login) = origin.login else { return Ok(()) };
        let programmes = Client::new(login)?.programmes(&origin.remote_id, &guide).await?;
        self.store.write(move |store| store.set_past(&guide, &programmes)).await
    }
}

async fn refresh(store: &Shared, source: &str) -> Result<()> {
    let (login, market) = store.read().login(source)?.context("this source cannot be refreshed")?;
    let client = Client::new(login)?;
    let entries = client.catalogue().await?;
    let name = source.to_owned();
    store.write(move |store| store.import(&name, market.as_deref(), &entries, false)).await?;

    let mut file = tempfile::tempfile()?;
    client.guide(&mut file).await?;
    let wanted = store.read().guides()?;
    let read = move || {
        file.rewind()?;
        xmltv::read(BufReader::new(file), &wanted, now() - 24 * HOUR)
    };
    let programmes = tokio::task::spawn_blocking(read).await??;
    let name = source.to_owned();
    store.write(move |store| store.set_guide(&name, &programmes)).await
}
