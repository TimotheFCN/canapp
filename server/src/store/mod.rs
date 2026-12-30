//! The catalogue on disk. Source entries are kept as received; titles and
//! versions are computed from them and can be rebuilt at any time.

pub mod matching;
pub mod schema;
pub mod secret;

use crate::catalogue::entry::{Entry, Kind, Technical};
use crate::catalogue::identify::{self, Doubt, Known};
use crate::catalogue::parse::Evidence;
use crate::catalogue::rules::{Hdr, Quality, Rules};
use crate::catalogue::text;
use crate::metadata::suggest;
use crate::store::secret::Safe;
use anyhow::{Context, Result, bail};
use matching::{read_again, rebuild};
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, OptionalExtension, params};
use schema::{STEPS, VIEWS};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use utoipa::ToSchema;

/// Who asks: some titles are not for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewer {
    pub account: i64,
    pub child: bool,
}

/// Below this share of its previous size, a new catalogue is suspicious.
const MIN_KEPT: f64 = 0.5;
/// Small catalogues can legitimately change a lot.
const DROP_CHECK_FROM: usize = 50;

pub struct Store {
    pub(crate) db: Connection,
    pub(crate) rules: Arc<Rules>,
    pub(crate) safe: Safe,
    /// On the connection that reads.
    viewer: Arc<Mutex<Option<Viewer>>>,
    /// Whether accounts may add sources that are in this network.
    local: bool,
    /// Of a temporary catalogue, deleted after everyone who uses it.
    folder: Option<Arc<TempDir>>,
}

pub(crate) const DAY: i64 = 24 * 3600;

pub(crate) fn now_exactly() -> f64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0.0, |d| d.as_secs_f64())
}

pub fn now() -> i64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64)
}

/// One way to watch a title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Version {
    pub id: i64,
    pub source: String,
    #[serde(skip)]
    pub source_id: i64,
    /// From a source that this account added.
    #[serde(default)]
    pub personal: bool,
    /// From a source that not everyone may use.
    #[serde(skip)]
    pub reserved: bool,
    pub name: String,
    pub category: Option<String>,
    pub market: Option<String>,
    pub quality: Option<Quality>,
    pub quality_from: Option<Evidence>,
    pub hdr: Option<Hdr>,
    pub subtitled: bool,
    pub multi_audio: bool,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_channels: Option<u8>,
    pub kbps: Option<u32>,
    /// Those of the sound, once it was played.
    #[serde(default)]
    pub languages: Vec<String>,
    /// Those of the subtitles that say everything, once the file was opened.
    #[serde(default)]
    pub subtitles: Option<Vec<String>>,
    pub catchup_days: u16,
    pub doubt: Option<Doubt>,
    /// About how many kilobits a second of it takes: `kbps` if that is likely,
    /// otherwise what is usual for such a picture.
    #[serde(default)]
    #[schema(required = true)]
    pub weight: u32,
}

impl Version {
    fn weighed(self) -> Version {
        // Some sources say nothing, zero, or bits.
        let known = self.kbps.filter(|kbps| (300..100_000).contains(kbps));
        let usual = match self.quality {
            Some(Quality::Uhd) => 16_000,
            Some(Quality::Fhd) => 5_000,
            Some(Quality::Hd) | None => 3_000,
            Some(Quality::Sd) => 1_500,
        };
        let dense = self.quality != Some(Quality::Uhd) && matches!(self.video_codec.as_deref(), Some("hevc" | "av1"));
        Version { weight: known.unwrap_or(if dense { usual * 3 / 5 } else { usual }), ..self }
    }
}

/// A film, series or channel, as a card shows it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Title {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub year: Option<u16>,
    pub market: Option<String>,
    pub event: bool,
    pub guide: Option<String>,
    pub image: Option<String>,
    /// A wide picture.
    pub wide: Option<String>,
    pub versions: usize,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Name,
    Recent,
    Popular,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Search<'a> {
    pub text: &'a str,
    pub kind: Option<Kind>,
    pub genre: Option<&'a str>,
    /// Only without a text, which sorts by relevance.
    pub sort: Sort,
    /// Of `region`: only what it offers.
    pub platform: Option<u32>,
    pub region: Option<&'a str>,
    /// Event channels are listed apart from the others.
    pub event: Option<bool>,
    /// The market shown first.
    pub home: Option<&'a str>,
    pub limit: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct Counts {
    pub kind: Kind,
    pub entries: usize,
    pub titles: usize,
    pub separators: usize,
    pub wrong_ids: usize,
    pub other_titles: usize,
}

pub(crate) fn json<T: DeserializeOwned>(s: &str) -> Result<T> {
    Ok(serde_json::from_str(s)?)
}

impl Store {
    /// `key` is the file with the key of the logins, made if there is none.
    pub fn open(path: &Path, key: &Path, rules: Rules) -> Result<Store> {
        Self::prepare(path, Arc::new(rules), Safe::open(key)?, None)
    }

    /// For what does not outlive the program, such as a test.
    pub fn temporary(rules: Rules) -> Result<Store> {
        let folder = Arc::new(tempfile::tempdir()?);
        Self::prepare(&folder.path().join("canapp.db"), Arc::new(rules), Safe::temporary(), Some(folder))
    }

    /// The same catalogue, only to read it.
    pub fn reader(&self) -> Result<Store> {
        let path = self.db.path().context("the catalogue has no file")?;
        let mut reader = Self::prepare(Path::new(path), self.rules.clone(), self.safe.clone(), self.folder.clone())?;
        reader.local = self.local;
        let viewer = reader.viewer.clone();
        let flags = FunctionFlags::SQLITE_DETERMINISTIC | FunctionFlags::SQLITE_INNOCUOUS;
        let child = viewer.clone();
        reader.db.create_scalar_function("viewer", 0, flags, move |_| Ok(viewer.lock().unwrap().map(|v| v.account)))?;
        reader
            .db
            .create_scalar_function("child", 0, flags, move |_| Ok(child.lock().unwrap().is_some_and(|v| v.child)))?;
        reader.db.execute_batch(VIEWS)?;
        reader.db.pragma_update(None, "query_only", true)?;
        Ok(reader)
    }

    /// Lets accounts add sources that are in this network, and not only on the
    /// internet.
    pub fn allow_local_sources(&mut self) {
        self.local = true;
    }

    pub fn allows_local_sources(&self) -> bool {
        self.local
    }

    fn prepare(path: &Path, rules: Arc<Rules>, safe: Safe, folder: Option<Arc<TempDir>>) -> Result<Store> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(20))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        // A step can replace a table that others refer to.
        db.pragma_update(None, "foreign_keys", false)?;
        let made: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if made > STEPS.len() {
            bail!("this catalogue was made by a newer version ({made})");
        }
        for (step, sql) in STEPS.iter().enumerate().skip(made) {
            db.execute_batch(&format!("BEGIN; {sql} PRAGMA user_version = {}; COMMIT;", step + 1))?;
        }
        db.pragma_update(None, "foreign_keys", true)?;
        if (1..STEPS.len()).contains(&made) {
            let tx = db.transaction()?;
            rebuild(&tx, &rules)?;
            tx.commit()?;
        }
        Ok(Store { db, rules, safe, viewer: Arc::default(), local: false, folder })
    }

    /// A folder for files that go with this catalogue, next to it.
    pub(crate) fn folder_for(&self, what: &str) -> Result<PathBuf> {
        Ok(format!("{}.{what}", self.db.path().context("the catalogue has no file")?).into())
    }

    /// Who the next answers are for: someone, or the server itself.
    pub(crate) fn read_for(&self, viewer: Option<Viewer>) {
        *self.viewer.lock().unwrap() = viewer;
    }

    /// Makes `entries` the content of a source of the administrator, which is
    /// added if there is none of this name.
    pub fn import(&mut self, name: &str, market: Option<&str>, entries: &[Entry], allow_drop: bool) -> Result<()> {
        let source = self.imported_source(name, market)?;
        self.import_into(source, entries, allow_drop)
    }

    /// Makes `entries` the current content of a source, all or nothing. The
    /// previous content stays if anything goes wrong.
    pub fn import_into(&mut self, source_id: i64, entries: &[Entry], allow_drop: bool) -> Result<()> {
        let tx = self.db.transaction()?;
        let source: String = tx.query_row("SELECT name FROM source WHERE id = ?1", [source_id], |r| r.get(0))?;
        for kind in Kind::ALL {
            let before: usize = tx.query_row(
                "SELECT count(*) FROM entry WHERE source_id = ?1 AND kind = ?2",
                params![source_id, kind.as_str()],
                |r| r.get(0),
            )?;
            let after = entries.iter().filter(|e| e.kind == kind).count();
            if !allow_drop && before >= DROP_CHECK_FROM && (after as f64) < before as f64 * MIN_KEPT {
                bail!("{source}: {} went from {before} to {after}, keeping the previous catalogue", kind.as_str());
            }
        }
        tx.execute_batch("CREATE TEMP TABLE seen (id INTEGER PRIMARY KEY)")?;
        {
            let mut put = tx.prepare(
                "INSERT INTO entry (source_id, kind, remote_id, data) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (source_id, kind, remote_id) DO UPDATE SET data = ?4 RETURNING id",
            )?;
            let mut seen = tx.prepare("INSERT OR IGNORE INTO seen VALUES (?1)")?;
            for e in entries {
                let id: i64 = put
                    .query_row(params![source_id, e.kind.as_str(), e.remote_id, serde_json::to_string(e)?], |r| {
                        r.get(0)
                    })?;
                seen.execute([id])?;
            }
        }
        tx.execute("DELETE FROM entry WHERE source_id = ?1 AND id NOT IN (SELECT id FROM seen)", [source_id])?;
        tx.execute_batch("DROP TABLE seen")?;
        rebuild(&tx, &self.rules)?;
        tx.execute("UPDATE source SET refreshed = ?2, error = NULL WHERE id = ?1", params![source_id, now()])?;
        tx.commit()?;
        Ok(())
    }

    /// Adds titles from the metadata service and matches everything again.
    pub fn learn(&mut self, known: &[Known]) -> Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut put = tx.prepare(
                "INSERT OR REPLACE INTO known (kind, tmdb, language, fetched, data) VALUES (?1, ?2, '', ?3, ?4)",
            )?;
            for k in known {
                put.execute(params![k.kind.as_str(), k.tmdb, now(), serde_json::to_string(k)?])?;
            }
        }
        rebuild(&tx, &self.rules)?;
        tx.commit()?;
        Ok(())
    }

    /// Applies everything learned since the last time.
    pub fn match_again(&mut self) -> Result<()> {
        self.learn(&[])
    }

    /// Remembers how long a film really is. True if this reveals that it is
    /// another film than the one it is listed as.
    pub fn measured(&self, version: i64, seconds: u32) -> Result<bool> {
        self.db.execute(
            "INSERT OR REPLACE INTO measured (entry_id, seconds) VALUES (?1, ?2)",
            params![version, seconds],
        )?;
        let minutes: Option<Option<u16>> = self
            .db
            .query_row(
                "SELECT k.data ->> '$.about.details.minutes' FROM version v
                 JOIN known k ON v.title_id = k.kind || ':tmdb:' || k.tmdb
                 WHERE v.entry_id = ?1 AND v.data ->> 'doubt' IS NULL",
                [version],
                |r| r.get(0),
            )
            .optional()?;
        let other = minutes.flatten().is_some_and(|m| identify::is_other_length(m, seconds));
        if other {
            let doubt = serde_json::to_string(&Doubt::OtherLength)?;
            self.db.execute(
                "UPDATE version SET data = json_set(data, '$.doubt', json(?2)) WHERE entry_id = ?1",
                params![version, doubt],
            )?;
        }
        Ok(other)
    }

    /// Remembers what is in the file of a version. What was `played` counts more
    /// than what a source declares.
    pub fn save_file(&mut self, version: i64, file: &Technical, played: bool) -> Result<()> {
        let tx = self.db.transaction()?;
        let changed = tx.execute(
            "INSERT INTO file (entry_id, played, data) VALUES (?1, ?2, ?3)
             ON CONFLICT (entry_id) DO UPDATE SET played = ?2, data = ?3 WHERE played <= ?2 AND data <> ?3",
            params![version, played, serde_json::to_string(file)?],
        )?;
        if changed > 0 {
            read_again(&tx, version, &self.rules)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn search(&self, search: Search) -> Result<Vec<Title>> {
        let key = text::key(search.text);
        let query = text::query(&key);
        let kind = search.kind.map(Kind::as_str);
        let filter = "NOT t.adult AND (?1 IS NULL OR t.kind = ?1) AND (?2 IS NULL OR t.event = ?2)
             AND (?8 IS NULL OR EXISTS (SELECT 1 FROM title_genre g WHERE g.title = t.rowid AND g.genre = ?8))
             AND (?9 IS NULL OR EXISTS
                 (SELECT 1 FROM offer WHERE region = ?10 AND platform = ?9 AND title_id = t.id))";
        let popular = suggest::popular(search.kind.unwrap_or(Kind::Movie));
        let values = params![
            kind,
            search.event,
            search.home,
            search.limit,
            search.offset,
            query,
            key,
            search.genre,
            search.platform,
            search.region,
            popular
        ];
        let home = "(?3 IS NOT NULL AND t.market IS NOT NULL AND t.market <> ?3)";
        let sql = if query.is_empty() {
            let order = match search.sort {
                Sort::Name => "t.key, t.year",
                // Titles without a poster invite nobody, and far years are mistakes.
                Sort::Recent => {
                    "t.image IS NULL, coalesce(t.year, 0) > strftime('%Y', 'now') + 1, t.year DESC, t.added DESC, t.key"
                }
                Sort::Popular => "p.rank IS NULL, p.rank, t.votes DESC, t.versions DESC, t.key",
            };
            // The order of the platform, or that of everything.
            let ranks = match (search.sort, search.platform) {
                (Sort::Popular, Some(_)) => {
                    "LEFT JOIN offer p ON p.region = ?10 AND p.platform = ?9 AND p.title_id = t.id"
                }
                (Sort::Popular, None) => {
                    "LEFT JOIN (SELECT j.value AS id, j.key AS rank FROM list l, json_each(l.data) j
                                WHERE l.name = ?11) p ON p.id = t.id"
                }
                _ => "",
            };
            format!(
                "FROM title t {ranks} WHERE {filter} AND ?6 = '' AND ?7 = '' AND ?11 <> '' ORDER BY {home}, {order} LIMIT ?4 OFFSET ?5"
            )
        } else {
            // The exact name, then names starting with the words, other names,
            // and what people of that name made.
            format!(
                "FROM title_search s JOIN title t ON t.rowid = s.rowid
                 WHERE title_search MATCH ?6 AND {filter} AND ?11 <> ''
                 ORDER BY {home}, t.key <> ?7, substr(t.key, 1, length(?7)) <> ?7,
                     t.rowid NOT IN (SELECT rowid FROM title_search WHERE title_search MATCH 'names : (' || ?6 || ')'),
                     t.votes DESC, t.versions DESC,
                     bm25(title_search), t.year DESC, t.key
                 LIMIT ?4 OFFSET ?5"
            )
        };
        self.titles(&sql, values)
    }

    /// Runs a query that starts at "FROM title t".
    pub(crate) fn titles(&self, from: &str, values: impl rusqlite::Params) -> Result<Vec<Title>> {
        let mut stmt = self.db.prepare_cached(&format!(
            "SELECT t.id, t.kind, t.name, t.year, t.market, t.event, t.guide, t.image, t.details ->> 'backdrop', t.versions {from}"
        ))?;
        let titles = stmt.query_map(values, |r| {
            Ok(Title {
                id: r.get(0)?,
                kind: kind_of(&r.get::<_, String>(1)?),
                name: r.get(2)?,
                year: r.get(3)?,
                market: r.get(4)?,
                event: r.get(5)?,
                guide: r.get(6)?,
                image: r.get(7)?,
                wide: r.get(8)?,
                versions: r.get(9)?,
            })
        })?;
        Ok(titles.collect::<rusqlite::Result<_>>()?)
    }

    /// The versions of a title, best first.
    pub fn versions(&self, title_id: &str) -> Result<Vec<Version>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT v.data, s.id, s.name, s.account_id IS NOT NULL,
                 NOT EXISTS (SELECT 1 FROM access WHERE account_id = 0 AND source_id = s.id)
             FROM version v JOIN source s ON s.id = v.source_id WHERE v.title_id = ?1 ORDER BY v.rank",
        )?;
        let rows =
            stmt.query_map([title_id], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        let mut versions = Vec::new();
        for row in rows {
            let (data, source_id, source, personal, reserved) = row?;
            versions.push(Version { source_id, source, personal, reserved, ..json::<Version>(&data)?.weighed() });
        }
        Ok(versions)
    }

    pub fn counts(&self) -> Result<Vec<Counts>> {
        Kind::ALL
            .into_iter()
            .map(|kind| {
                let one = |sql: &str| -> Result<usize> {
                    Ok(self.db.query_row(sql, [kind.as_str()], |r| r.get(0)).optional()?.unwrap_or(0))
                };
                let doubts = |doubt: &str| {
                    one(&format!(
                        "SELECT count(*) FROM version v JOIN entry e ON e.id = v.entry_id
                         WHERE e.kind = ?1 AND v.data ->> 'doubt' = '{doubt}'"
                    ))
                };
                Ok(Counts {
                    kind,
                    entries: one("SELECT count(*) FROM entry WHERE kind = ?1")?,
                    titles: one("SELECT count(DISTINCT id) FROM title WHERE kind = ?1")?,
                    separators: one(
                        "SELECT count(*) FROM entry WHERE kind = ?1 AND id NOT IN (SELECT entry_id FROM version)",
                    )?,
                    wrong_ids: doubts("wrong-id")?,
                    other_titles: doubts("other-title")?,
                })
            })
            .collect()
    }
}

pub(crate) fn kind_of(s: &str) -> Kind {
    Kind::ALL.into_iter().find(|k| k.as_str() == s).expect("kinds are written by us")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::xtream::Login;
    use serde_json::json;

    #[test]
    fn an_older_catalogue_keeps_who_could_see_what() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let (path, key) = (folder.path().join("old.db"), folder.path().join("old.key"));
        let login = |word: &str| Login {
            url: "http://tv.example".into(),
            username: "someone".into(),
            password: word.into(),
            public: false,
        };
        {
            let safe = Safe::open(&key)?;
            let db = Connection::open(&path)?;
            for (step, sql) in STEPS[..3].iter().enumerate() {
                db.execute_batch(&format!("BEGIN; {sql} PRAGMA user_version = {}; COMMIT;", step + 1))?;
            }
            db.execute_batch(
                "INSERT INTO account (id, name, key, password, kind)
                     VALUES (1, 'Ana', 'ana', '', 'admin'), (2, 'Bo', 'bo', '', 'personal');
                 INSERT INTO profile (id, account_id, name, colour, language, market, child, original)
                     VALUES (1, 1, 'Ana', 0, 'fr', 'fr', 0, 0), (2, 2, 'Bo', 0, 'fr', 'fr', 0, 0);",
            )?;
            for (id, name, account) in [(1, "Common", None), (2, "Reserved", Some(2))] {
                let sealed = safe.seal(&format!("source {name}"), &serde_json::to_string(&login(name))?)?;
                db.execute(
                    "INSERT INTO source (id, name, account_id, login, streams, refreshed) VALUES (?1, ?2, ?3, ?4, 3, 9)",
                    params![id, name, account, sealed],
                )?;
                let film = json!({"kind": "movie", "remote_id": "1", "name": format!("{name} (1927)")});
                db.execute(
                    "INSERT INTO entry (id, source_id, kind, remote_id, data) VALUES (?1, ?1, 'movie', '1', ?2)",
                    params![id, film.to_string()],
                )?;
                db.execute(
                    "INSERT INTO download (id, profile_id, player, source_id, entry_id, kind, remote_id, quality,
                         title_id, season, number, added, seen)
                     VALUES (?1, 2, 'phone', ?1, ?1, 'movie', '1', '\"hd\"', ?1, 0, 0, 1, 1)",
                    params![id],
                )?;
            }
        }
        let store = Store::open(&path, &key, Rules::default())?;
        let broken: i64 = store.db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
        assert_eq!(broken, 0);
        let sources = store.sources(None)?;
        assert_eq!(sources.iter().map(|s| s.accounts.clone()).collect::<Vec<_>>(), [None, Some(vec![2])]);
        assert_eq!((sources[1].streams, sources[1].refreshed), (3, Some(9)));
        assert_eq!(store.login(2)?.expect("it had one").password, "Reserved");
        assert_eq!(store.downloads(2, "phone")?.len(), 2);
        assert!(store.accounts()?.iter().all(|a| a.may_add_sources));
        let reader = store.reader()?;
        for (account, films) in [(1, 1), (2, 2)] {
            reader.read_for(Some(Viewer { account, child: false }));
            assert_eq!(reader.search(Search { limit: 9, ..Default::default() })?.len(), films);
        }
        Ok(())
    }
}
