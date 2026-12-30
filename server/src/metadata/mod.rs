//! Keeping what the metadata service says about our titles: little by little
//! in the background, and at once for what someone opens.
//!
//! Their terms allow keeping it for six months. Everything is asked again
//! before that, and deleted if that fails.

pub mod platforms;
pub mod suggest;
pub mod tmdb;

use crate::catalogue::Shared;
use crate::catalogue::entry::Kind;
use crate::catalogue::identify::{self, Known};
use crate::catalogue::text;
use crate::metadata::tmdb::{Client, Episode, Refused};
use crate::store::matching::Shown;
use crate::store::{DAY, Store, json, kind_of, now};
use anyhow::Result;
use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesOrdered;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;
use utoipa::ToSchema;

const KEEP: i64 = 175 * DAY;
const SEARCH_AGAIN: i64 = 120 * DAY;
/// New episodes come every week.
const SEASONS_AGAIN: i64 = 5 * DAY;

/// Half of what the service allows, for the background only.
const PACE: Duration = Duration::from_millis(50);
const AT_ONCE: usize = 4;
/// Matching everything takes seconds, so not after each answer.
const MATCH_EVERY: Duration = Duration::from_secs(10 * 60);
/// Someone is waiting for the page.
const PATIENCE: Duration = Duration::from_secs(4);

#[derive(Clone, Deserialize, ToSchema)]
pub struct NewMetadata {
    /// The personal key or token from the service's site. Never shown again.
    /// Without it, the one given before is kept.
    pub token: Option<String>,
    /// Language of titles and descriptions, such as "fr".
    pub language: String,
}

/// Never contains the token.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct MetadataState {
    /// Nothing if there is no token.
    pub language: Option<String>,
    /// Titles still to be asked about.
    pub left: usize,
    /// The service did not answer, or not accept the token any more.
    pub failing: bool,
}

#[derive(Clone)]
pub struct Metadata(Arc<Inner>);

struct Inner {
    store: Shared,
    address: String,
    service: Mutex<Option<Arc<Client>>>,
    changed: tokio::sync::Notify,
    left: AtomicUsize,
    failing: AtomicBool,
}

impl Metadata {
    pub fn new(store: Shared, address: &str) -> Result<Metadata> {
        let saved = {
            let store = store.read();
            // Without its key file, the server must still start.
            store.setting("metadata-token").and_then(|t| Ok(t.zip(store.setting("metadata-language")?)))
        };
        let saved = saved.unwrap_or_else(|e| {
            eprintln!("reading the metadata token: {e:#}");
            None
        });
        let service = match saved {
            Some((token, language)) => Some(Arc::new(Client::new(address, &token, &language)?)),
            None => None,
        };
        Ok(Metadata(Arc::new(Inner {
            store,
            address: address.to_owned(),
            service: Mutex::new(service),
            changed: tokio::sync::Notify::new(),
            left: AtomicUsize::new(0),
            failing: AtomicBool::new(false),
        })))
    }

    pub(crate) fn store(&self) -> &Shared {
        &self.0.store
    }

    pub(crate) fn service(&self) -> Option<Arc<Client>> {
        self.0.service.lock().unwrap().clone()
    }

    fn is_current(&self, service: &Arc<Client>) -> bool {
        self.service().is_some_and(|s| Arc::ptr_eq(&s, service))
    }

    pub fn state(&self) -> MetadataState {
        MetadataState {
            language: self.service().map(|s| s.language.clone()),
            left: self.0.left.load(Ordering::Relaxed),
            failing: self.0.failing.load(Ordering::Relaxed),
        }
    }

    /// There may be new titles.
    pub fn wake(&self) {
        self.0.changed.notify_one();
    }

    /// False if the service refuses the token.
    pub async fn connect(&self, new: &NewMetadata) -> Result<bool> {
        let given = new.token.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned);
        let token = match given {
            Some(token) => Some(token),
            None => self.0.store.read().setting("metadata-token")?,
        };
        let Some(token) = token else { return Ok(false) };
        let service = Client::new(&self.0.address, &token, &new.language)?;
        match service.check().await {
            Err(e) if e.is::<Refused>() => return Ok(false),
            checked => checked?,
        }
        let language = new.language.clone();
        let save = move |store: &mut Store| {
            store.set_setting("metadata-token", Some(&token))?;
            store.set_setting("metadata-language", Some(&language))
        };
        self.0.store.write(save).await?;
        *self.0.service.lock().unwrap() = Some(Arc::new(service));
        self.0.failing.store(false, Ordering::Relaxed);
        self.wake();
        Ok(true)
    }

    /// What is already known stays until it is too old.
    pub async fn disconnect(&self) -> Result<()> {
        self.0.store.write(|store| store.set_setting("metadata-token", None)).await?;
        *self.0.service.lock().unwrap() = None;
        self.0.left.store(0, Ordering::Relaxed);
        self.0.failing.store(false, Ordering::Relaxed);
        Ok(())
    }

    /// Learns about a title now, because someone opened it. Without an answer
    /// in time, what the source says will do.
    pub async fn ask_about(&self, title_id: &str) {
        let Some(service) = self.service() else { return };
        let Some((kind, id)) = identify::tmdb_of(title_id) else { return };
        let asked = async {
            if self.0.store.read().knows(kind, id, &service.language)? {
                return Ok(());
            }
            let known = service.about(kind, id).await?;
            self.save_known(&service, kind, id, known).await
        };
        report(title_id, tokio::time::timeout(PATIENCE, asked).await);
    }

    /// Learns about the episodes of a series: those of its sources or, before
    /// they answered, those there should be.
    pub async fn ask_about_episodes(&self, title_id: &str) {
        let Some(service) = self.service() else { return };
        let Some((Kind::Series, id)) = identify::tmdb_of(title_id) else { return };
        let asked = async {
            let missing = self.0.store.read().unknown_seasons(title_id, id, &service.language)?;
            if missing.is_empty() {
                return Ok(());
            }
            let seasons = service.seasons(id, &missing).await?;
            self.0.store.write(move |store| store.save_seasons(id, &service.language, &seasons)).await
        };
        report(title_id, tokio::time::timeout(PATIENCE, asked).await);
    }

    pub async fn keep_learning(self) {
        loop {
            let wait = match self.learn().await {
                Ok(()) => {
                    self.0.failing.store(false, Ordering::Relaxed);
                    Duration::from_secs(3600)
                }
                Err(e) => {
                    eprintln!("metadata: {e:#}");
                    self.0.failing.store(true, Ordering::Relaxed);
                    Duration::from_secs(if e.is::<Refused>() { 3600 } else { 120 })
                }
            };
            let _ = tokio::time::timeout(wait, self.0.changed.notified()).await;
        }
    }

    /// Asks about everything that is not known, then looks for the titles the
    /// sources identify badly.
    async fn learn(&self) -> Result<()> {
        if self.0.store.write(|store| store.forget_old_metadata()).await? {
            self.match_again().await?;
        }
        let Some(service) = self.service() else { return Ok(()) };
        self.learn_likes(&service).await?;
        let platforms = self.learn_offers(&service).await;
        let wanted = self.0.store.read().wanted(&service.language)?;
        if self.ask_all(&service, wanted).await? {
            self.match_again().await?;
        }
        let unclear = self.0.store.read().unsearched()?;
        let mut found = false;
        let mut pace = tokio::time::interval(PACE);
        for (kind, name, year) in unclear {
            if !self.is_current(&service) {
                return Ok(());
            }
            pace.tick().await;
            for id in service.search(kind, &name, year).await? {
                if !self.0.store.read().knows(kind, id, &service.language)? {
                    pace.tick().await;
                    let known = service.about(kind, id).await?;
                    self.save_known(&service, kind, id, known).await?;
                    found = true;
                }
            }
            self.0.store.write(move |store| store.searched(kind, &name, year)).await?;
        }
        if found {
            self.match_again().await?;
        }
        // Without it, everything else still works.
        platforms
    }

    /// True if there were answers since everything was last matched.
    async fn ask_all(&self, service: &Arc<Client>, wanted: Vec<(Kind, u32)>) -> Result<bool> {
        let left = &self.0.left;
        left.store(wanted.len(), Ordering::Relaxed);
        let pace = tokio::sync::Mutex::new(tokio::time::interval(PACE));
        let mut answers = futures_util::stream::iter(wanted)
            .map(|(kind, id)| {
                let pace = &pace;
                async move {
                    pace.lock().await.tick().await;
                    (kind, id, service.about(kind, id).await)
                }
            })
            .buffer_unordered(AT_ONCE);
        let (mut learned, mut failures) = (false, 0);
        let mut matched = Instant::now();
        while let Some((kind, id, answer)) = answers.next().await {
            // The language or the token changed meanwhile.
            if !self.is_current(service) {
                left.store(0, Ordering::Relaxed);
                return Ok(learned);
            }
            match answer {
                Ok(known) => {
                    self.save_known(service, kind, id, known).await?;
                    (learned, failures) = (true, 0);
                    left.fetch_sub(1, Ordering::Relaxed);
                }
                // A strange answer about one title must not stop the others.
                Err(e) if failures < 5 && !e.is::<Refused>() => {
                    eprintln!("metadata of {} {id}: {e:#}", kind.as_str());
                    failures += 1;
                }
                Err(e) => return Err(e),
            }
            if learned && matched.elapsed() > MATCH_EVERY {
                self.match_again().await?;
                (learned, matched) = (false, Instant::now());
            }
        }
        left.store(0, Ordering::Relaxed);
        Ok(learned)
    }

    async fn match_again(&self) -> Result<()> {
        self.0.store.write(|store| store.match_again()).await
    }

    async fn save_known(&self, service: &Client, kind: Kind, id: u32, known: Option<Known>) -> Result<()> {
        let language = service.language.clone();
        self.0.store.write(move |store| store.save_known(kind, id, &language, known.as_ref())).await
    }
}

/// Asks many things one after the other, at the pace of the background. The
/// answers keep their order.
pub(crate) async fn each<'a, T: Send, R: Send>(
    things: Vec<T>,
    ask: impl Fn(T) -> BoxFuture<'a, Result<R>> + Send,
) -> Result<Vec<R>> {
    let mut pace = tokio::time::interval(PACE);
    let (mut things, mut asked) = (things.into_iter(), FuturesOrdered::new());
    let mut answers = Vec::new();
    loop {
        if asked.len() < AT_ONCE
            && let Some(thing) = things.next()
        {
            pace.tick().await;
            asked.push_back(ask(thing));
        } else {
            let Some(answer) = asked.next().await else { return Ok(answers) };
            answers.push(answer?);
        }
    }
}

fn report(title_id: &str, asked: Result<Result<()>, tokio::time::error::Elapsed>) {
    match asked {
        Ok(Ok(())) => {}
        Ok(Err(e)) => eprintln!("metadata of {title_id}: {e:#}"),
        Err(_) => eprintln!("metadata of {title_id}: no answer in time"),
    }
}

impl Store {
    pub fn setting(&self, name: &str) -> Result<Option<String>> {
        let mut stmt = self.db.prepare_cached("SELECT value FROM setting WHERE name = ?1")?;
        let sealed: Option<Vec<u8>> = stmt.query_row([name], |r| r.get(0)).optional()?;
        sealed.map(|s| self.safe.read(name, &s)).transpose()
    }

    pub fn set_setting(&self, name: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.db.execute(
                "INSERT OR REPLACE INTO setting (name, value) VALUES (?1, ?2)",
                params![name, self.safe.seal(name, v)?],
            )?,
            None => self.db.execute("DELETE FROM setting WHERE name = ?1", [name])?,
        };
        Ok(())
    }

    /// Asked in this language, even if the service had nothing.
    fn knows(&self, kind: Kind, tmdb: u32, language: &str) -> Result<bool> {
        let mut stmt = self.db.prepare_cached(
            "SELECT 1 FROM known WHERE kind = ?1 AND tmdb = ?2 AND language = ?3
               AND (data IS NULL OR data ->> '$.about.original' IS NOT NULL)",
        )?;
        Ok(stmt.exists(params![kind.as_str(), tmdb, language])?)
    }

    /// The language a film or series was made in.
    pub fn original_language(&self, title_id: &str) -> Result<Option<String>> {
        let Some((kind, tmdb)) = identify::tmdb_of(title_id) else { return Ok(None) };
        let mut stmt =
            self.db.prepare_cached("SELECT data ->> '$.about.original' FROM known WHERE kind = ?1 AND tmdb = ?2")?;
        let language: Option<Option<String>> = stmt.query_row(params![kind.as_str(), tmdb], |r| r.get(0)).optional()?;
        // "xx" is a film without words.
        Ok(language.flatten().filter(|l| !l.is_empty() && l != "xx"))
    }

    /// The IDs to ask about: those never asked first, starting with what people
    /// watch, then the newest titles, which the first screen shows.
    fn wanted(&self, language: &str) -> Result<Vec<(Kind, u32)>> {
        let mut stmt = self.db.prepare(
            "WITH claim (kind, tmdb, title_id) AS (
                 SELECT e.kind, CAST(e.data ->> 'tmdb' AS INTEGER), v.title_id
                 FROM entry e LEFT JOIN version v ON v.entry_id = e.id
                 WHERE e.kind <> 'live' AND e.data ->> 'tmdb' IS NOT NULL
                 UNION
                 SELECT kind, CAST(substr(id, instr(id, ':tmdb:') + 6) AS INTEGER), id
                 FROM title WHERE id LIKE '%:tmdb:%')
             SELECT c.kind, c.tmdb FROM claim c
             LEFT JOIN known k ON k.kind = c.kind AND k.tmdb = c.tmdb
             LEFT JOIN title t ON t.id = c.title_id
             WHERE k.tmdb IS NULL OR k.language <> ?1 OR k.fetched < ?2 - 86400 * CASE
                 WHEN k.data IS NULL THEN 30
                 -- Recent titles still get their poster and description.
                 WHEN k.data ->> 'year' >= strftime('%Y', 'now') - 1 THEN 14
                 ELSE 120 END
             GROUP BY 1, 2
             ORDER BY k.tmdb IS NOT NULL,
                 max(c.title_id IN (SELECT title_id FROM watch UNION SELECT title_id FROM favourite)) DESC,
                 max(CASE WHEN t.year <= CAST(strftime('%Y', 'now') AS INTEGER) THEN t.year END) DESC,
                 max(t.added) DESC, 2",
        )?;
        let wanted = stmt.query_map(params![language, now()], |r| Ok((kind_of(&r.get::<_, String>(0)?), r.get(1)?)))?;
        Ok(wanted.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps what the service said, or that it does not have this ID. The title
    /// shows it at once; merging follows when everything is matched again.
    pub fn save_known(&mut self, kind: Kind, tmdb: u32, language: &str, known: Option<&Known>) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO known (kind, tmdb, language, fetched, data) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind.as_str(), tmdb, language, now(), known.map(serde_json::to_string).transpose()?],
        )?;
        let id = identify::Identity::Tmdb(kind, tmdb).to_string();
        if let Some(known) = known {
            for (rowid, mut shown) in Shown::load(&tx, &id)? {
                // A wrong ID must not rename the title.
                if identify::is_about(known, &text::key(&shown.name), shown.year) {
                    shown.learn(known);
                    shown.save(&tx, rowid, known.titles.iter().map(|t| text::key(t)))?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// True if some titles lost their description.
    fn forget_old_metadata(&self) -> Result<bool> {
        self.db.execute("DELETE FROM season WHERE fetched < ?1", [now() - KEEP])?;
        self.db.execute("DELETE FROM lookup WHERE fetched < ?1", [now() - SEARCH_AGAIN])?;
        self.db.execute("DELETE FROM list WHERE fetched < ?1", [now() - KEEP])?;
        self.db.execute(
            "DELETE FROM offer WHERE (region, platform) IN (SELECT region, id FROM platform WHERE fetched < ?1)",
            [now() - KEEP],
        )?;
        Ok(self.db.execute("DELETE FROM known WHERE fetched < ?1", [now() - KEEP])? > 0)
    }

    /// Names whose ID is missing or wrong, not searched for yet.
    fn unsearched(&self) -> Result<Vec<(Kind, String, u16)>> {
        let mut stmt =
            self.db.prepare("SELECT kind, name, year FROM lookup WHERE fetched IS NULL ORDER BY key, year")?;
        let rows = stmt.query_map([], |r| Ok((kind_of(&r.get::<_, String>(0)?), r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn searched(&self, kind: Kind, name: &str, year: u16) -> Result<()> {
        self.db.execute(
            "UPDATE lookup SET fetched = ?4 WHERE kind = ?1 AND name = ?2 AND year = ?3",
            params![kind.as_str(), name, year, now()],
        )?;
        Ok(())
    }

    /// Seasons that the source has and that were not asked about lately.
    fn unknown_seasons(&self, title_id: &str, tmdb: u32, language: &str) -> Result<Vec<u16>> {
        let mut seasons: Vec<u16> = self.source_episodes(title_id)?.into_iter().map(|(_, e)| e.season).collect();
        seasons.sort_unstable();
        seasons.dedup();
        if seasons.is_empty() {
            // As many as one question can hold.
            seasons = (1..=20).collect();
        }
        let mut fresh = self.db.prepare_cached(
            "SELECT 1 FROM season WHERE tmdb = ?1 AND number = ?2 AND language = ?3 AND fetched > ?4",
        )?;
        let mut missing = Vec::new();
        for season in seasons {
            if !fresh.exists(params![tmdb, season, language, now() - SEASONS_AGAIN])? {
                missing.push(season);
            }
        }
        Ok(missing)
    }

    fn save_seasons(&self, tmdb: u32, language: &str, seasons: &[(u16, Vec<Episode>)]) -> Result<()> {
        for (number, episodes) in seasons {
            self.db.execute(
                "INSERT OR REPLACE INTO season (tmdb, number, language, fetched, data) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![tmdb, number, language, now(), serde_json::to_string(episodes)?],
            )?;
        }
        Ok(())
    }

    /// Every episode of a series that was shown already, by season.
    pub(crate) fn known_episodes(&self, tmdb: u32) -> Result<Vec<(u16, Episode)>> {
        let mut stmt = self.db.prepare_cached("SELECT number, data FROM season WHERE tmdb = ?1 AND number > 0")?;
        let seasons = stmt.query_map([tmdb], |r| Ok((r.get::<_, u16>(0)?, r.get::<_, String>(1)?)))?;
        let today: String = self.db.query_row("SELECT date('now')", [], |r| r.get(0))?;
        let mut all = Vec::new();
        for season in seasons {
            let (number, episodes) = season?;
            let shown =
                json::<Vec<Episode>>(&episodes)?.into_iter().filter(|e| e.aired.as_ref().is_none_or(|d| *d <= today));
            all.extend(shown.map(|e| (number, e)));
        }
        Ok(all)
    }

    pub(crate) fn known_season(&self, tmdb: u32, number: u16) -> Result<Vec<Episode>> {
        let mut stmt = self.db.prepare_cached("SELECT data FROM season WHERE tmdb = ?1 AND number = ?2")?;
        let data: Option<String> = stmt.query_row(params![tmdb, number], |r| r.get(0)).optional()?;
        data.map_or(Ok(Vec::new()), |d| json(&d))
    }
}
