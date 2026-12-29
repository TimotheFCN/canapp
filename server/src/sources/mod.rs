//! The subscriptions and files the catalogue comes from.

pub mod refresh;
pub mod xmltv;
pub mod xtream;

use crate::catalogue::entry::{Details, Kind, Programme};
use crate::catalogue::text;
use crate::sources::xtream::{About, Login};
use crate::store::matching::{rebuild, set_apart};
use crate::store::{DAY, Store, json, kind_of, now};
use anyhow::Result;
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use utoipa::ToSchema;

#[derive(Clone, Deserialize, ToSchema)]
pub struct NewSource {
    pub name: String,
    pub url: String,
    pub username: String,
    pub password: String,
    /// Country of names that do not say.
    pub market: Option<String>,
    /// Streams the subscription allows at the same time.
    pub streams: u8,
    /// The only account that may use it; everyone if there is none.
    #[serde(default)]
    pub account: Option<i64>,
}

/// Never contains the login.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Source {
    pub name: String,
    /// The only account that may use it; everyone if there is none.
    pub account: Option<i64>,
    pub market: Option<String>,
    pub streams: u8,
    /// Imported from a file, it can be browsed but not played.
    pub playable: bool,
    /// Unix seconds.
    pub refreshed: Option<i64>,
    pub error: Option<String>,
    pub refreshing: bool,
}

/// Where a version is played from.
#[derive(Clone)]
pub struct Origin {
    pub source: String,
    pub streams: u8,
    pub login: Option<Login>,
    pub kind: Kind,
    pub remote_id: String,
    pub extension: Option<String>,
}

/// A version whose source has something to say.
pub struct Unasked {
    pub version: i64,
    pub source: String,
    /// It never said anything yet.
    pub never: bool,
}

/// What a login is encrypted for.
fn place(source: &str) -> String {
    format!("source {source}")
}

fn put_programme(tx: &Transaction, source: i64, p: &Programme) -> Result<()> {
    let mut put = tx.prepare_cached(
        "INSERT OR IGNORE INTO programme (source_id, guide, start, stop, data) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    if put.execute(params![source, p.guide, p.start, p.stop, serde_json::to_string(p)?])? > 0 {
        tx.prepare_cached("INSERT INTO programme_search (rowid, name) VALUES (?1, ?2)")?
            .execute(params![tx.last_insert_rowid(), text::key(&p.title)])?;
    }
    Ok(())
}

/// Longer than this, it is the name of a whole evening and not a programme.
const EVENING: i64 = 4 * 3600;

/// A channel shows one thing at a time, but some guides contain the same day
/// twice, a few minutes apart. What starts when a programme ends goes on with
/// it, and what starts meanwhile is of the other telling. Without anything that
/// goes on, the hours are only imprecise: a programme ends when the next starts.
fn one_at_a_time(programmes: &[Programme]) -> Vec<Programme> {
    let mut guides: BTreeMap<&str, BTreeMap<i64, &Programme>> = BTreeMap::new();
    for p in programmes {
        guides.entry(&p.guide).or_default().entry(p.start).or_insert(p);
    }
    let mut all: Vec<Programme> = Vec::with_capacity(programmes.len());
    for guide in guides.values() {
        let mut current: Option<Programme> = None;
        for (&start, &p) in guide {
            if let Some(mut on) = current.take() {
                let overlaps = start < on.stop;
                if overlaps && on.stop - on.start <= EVENING && guide.contains_key(&on.stop) {
                    current = Some(on);
                    continue;
                }
                on.stop = on.stop.min(start);
                all.push(on);
            }
            current = Some(p.clone());
        }
        all.extend(current);
    }
    all
}

impl Store {
    pub(crate) fn read_login(&self, source: &str, sealed: Option<Vec<u8>>) -> Result<Option<Login>> {
        sealed.map(|s| json(&self.safe.read(&place(source), &s)?)).transpose()
    }

    pub fn sources(&self) -> Result<Vec<Source>> {
        let mut stmt = self.db.prepare_cached("SELECT * FROM source ORDER BY id")?;
        let sources = stmt.query_map([], |r| {
            Ok(Source {
                name: r.get("name")?,
                account: r.get("account_id")?,
                market: r.get("market")?,
                streams: r.get("streams")?,
                playable: r.get::<_, Option<Vec<u8>>>("login")?.is_some(),
                refreshed: r.get("refreshed")?,
                error: r.get("error")?,
                refreshing: false,
            })
        })?;
        Ok(sources.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_source(&mut self, s: &NewSource) -> Result<()> {
        let name = s.name.trim();
        let login = Login {
            url: s.url.trim().to_owned(),
            username: s.username.trim().to_owned(),
            password: s.password.clone(),
        };
        let login = self.safe.seal(&place(name), &serde_json::to_string(&login)?)?;
        let tx = self.db.transaction()?;
        let owner = "SELECT account_id FROM source WHERE name = ?1";
        let before: Option<Option<i64>> = tx.query_row(owner, [name], |r| r.get(0)).optional()?;
        tx.execute(
            "INSERT INTO source (name, market, login, streams, account_id) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (name) DO UPDATE SET market = ?2, login = ?3, streams = ?4, account_id = ?5",
            params![name, s.market, login, s.streams.max(1), s.account],
        )?;
        // What it already brought changes hands at once.
        if before.is_some_and(|b| b != s.account) {
            rebuild(&tx, &self.rules)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn source_failed(&self, name: &str, error: &str) -> Result<()> {
        self.db.execute("UPDATE source SET error = ?2 WHERE name = ?1", params![name, error])?;
        Ok(())
    }

    /// The login and market of a source that can be refreshed.
    pub fn login(&self, name: &str) -> Result<Option<(Login, Option<String>)>> {
        let mut stmt = self.db.prepare_cached("SELECT login, market FROM source WHERE name = ?1")?;
        let Some((login, market)) = stmt.query_row([name], |r| Ok((r.get(0)?, r.get(1)?))).optional()? else {
            return Ok(None);
        };
        Ok(self.read_login(name, login)?.map(|login| (login, market)))
    }

    pub fn origin(&self, version: i64) -> Result<Option<Origin>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT s.*, e.kind AS kind, e.remote_id AS remote_id, e.data ->> 'extension' AS extension
             FROM entry e JOIN source s ON s.id = e.source_id WHERE e.id = ?1",
        )?;
        let found = stmt
            .query_row([version], |r| {
                let origin = Origin {
                    source: r.get("name")?,
                    streams: r.get("streams")?,
                    login: None,
                    kind: kind_of(&r.get::<_, String>("kind")?),
                    remote_id: r.get("remote_id")?,
                    extension: r.get("extension")?,
                };
                Ok((origin, r.get("login")?))
            })
            .optional()?;
        let Some((mut origin, login)) = found else { return Ok(None) };
        origin.login = self.read_login(&origin.source, login)?;
        Ok(Some(origin))
    }

    /// Versions of a title whose source was not asked about it lately, the best
    /// first. Series get new episodes every day, films hardly change.
    pub fn unasked(&self, title_id: &str) -> Result<Vec<Unasked>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT v.entry_id, s.name, a.entry_id IS NULL
             FROM version v JOIN entry e ON e.id = v.entry_id JOIN source s ON s.id = e.source_id
             LEFT JOIN answer a ON a.entry_id = v.entry_id
             WHERE v.title_id = ?1 AND e.kind <> 'live' AND s.login IS NOT NULL
               AND coalesce(a.fetched, 0) < ?2 - ?3 * CASE e.kind WHEN 'series' THEN 1 ELSE 30 END
             ORDER BY v.rank",
        )?;
        let unasked = stmt.query_map(params![title_id, now(), DAY], |r| {
            Ok(Unasked { version: r.get(0)?, source: r.get(1)?, never: r.get(2)? })
        })?;
        Ok(unasked.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether some source already said something about this title.
    pub fn is_answered(&self, title_id: &str) -> Result<bool> {
        let sql = "SELECT 1 FROM version v JOIN answer a ON a.entry_id = v.entry_id WHERE v.title_id = ?1";
        Ok(self.db.prepare_cached(sql)?.exists([title_id])?)
    }

    /// Keeps what a source said about one film or series. The title shows it
    /// at once; its genres follow at the next refresh.
    pub fn save_answer(&mut self, version: i64, about: &About) -> Result<()> {
        let About { details, episodes, technical } = about;
        self.db.execute(
            "INSERT OR REPLACE INTO answer (entry_id, fetched, details, episodes) VALUES (?1, ?2, ?3, ?4)",
            params![version, now(), serde_json::to_string(details)?, serde_json::to_string(episodes)?],
        )?;
        let title: Option<(String, String)> = self
            .db
            .query_row(
                "SELECT t.id, t.details FROM title t JOIN version v ON v.title_id = t.id WHERE v.entry_id = ?1",
                [version],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((id, known)) = title {
            let mut known: Details = json(&known)?;
            known.complete_with(details);
            self.db
                .execute("UPDATE title SET details = ?2 WHERE id = ?1", params![id, serde_json::to_string(&known)?])?;
        }
        technical.as_ref().map_or(Ok(()), |file| self.save_file(version, file, false))
    }

    /// The guide identifiers used by the channels.
    pub fn guides(&self) -> Result<HashSet<String>> {
        let mut stmt = self.db.prepare("SELECT DISTINCT guide FROM title WHERE guide IS NOT NULL")?;
        Ok(stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Replaces the past of one guide with what a source remembers of it.
    pub fn set_past(&mut self, guide: &str, programmes: &[Programme]) -> Result<()> {
        let past: Vec<_> = one_at_a_time(programmes).into_iter().filter(|p| p.stop <= now()).collect();
        let Some(first) = past.iter().map(|p| p.start).min() else { return Ok(()) };
        let tx = self.db.transaction()?;
        // The one source whose programmes are shown for this guide.
        let source: Option<i64> =
            tx.query_row("SELECT min(source_id) FROM programme WHERE guide = ?1", [guide], |r| r.get(0))?;
        let Some(source) = source else { return Ok(()) };
        tx.execute(
            "DELETE FROM programme WHERE guide = ?1 AND source_id = ?2 AND start >= ?3 AND stop <= ?4",
            params![guide, source, first, now()],
        )?;
        for p in &past {
            put_programme(&tx, source, p)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Replaces what a source announces. What it no longer says of the past
    /// stays, for as long as the channel can be watched again.
    pub fn set_guide(&mut self, source: &str, programmes: &[Programme]) -> Result<()> {
        let mut first: HashMap<&str, i64> = HashMap::new();
        for p in programmes {
            first.entry(&p.guide).and_modify(|f| *f = p.start.min(*f)).or_insert(p.start);
        }
        let tx = self.db.transaction()?;
        let id: i64 = tx.query_row("SELECT id FROM source WHERE name = ?1", [source], |r| r.get(0))?;
        tx.execute(
            "DELETE FROM programme WHERE source_id = ?1 AND (stop > ?2 OR NOT EXISTS
                 (SELECT 1 FROM title t JOIN version v ON v.title_id = t.id
                  WHERE t.guide = programme.guide AND v.data ->> 'catchup_days' * ?3 > ?2 - start))",
            params![id, now(), DAY],
        )?;
        for (guide, first) in first {
            tx.prepare_cached("DELETE FROM programme WHERE source_id = ?1 AND guide = ?2 AND stop > ?3")?
                .execute(params![id, guide, first])?;
        }
        for p in &one_at_a_time(programmes) {
            put_programme(&tx, id, p)?;
        }
        set_apart(&tx)?;
        tx.commit()?;
        Ok(())
    }
}
