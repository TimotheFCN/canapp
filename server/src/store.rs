//! The catalogue on disk. Source entries are kept as received; titles and
//! versions are computed from them and can be rebuilt at any time.

use crate::entry::{Details, Entry, Kind, Technical};
use crate::identify::{self, Doubt, Identity, Known, Match, Reference};
use crate::read::{self, Evidence, Facts, Reading};
use crate::rules::{Hdr, Quality, Rules};
use crate::secret::Safe;
use crate::suggest;
use crate::text;
use crate::tmdb;
use anyhow::{Context, Result, bail};
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, OptionalExtension, ToSql, Transaction, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use utoipa::ToSchema;

/// What makes a catalogue, step by step. A step that was published never
/// changes: new ones bring older catalogues up to date.
const STEPS: [&str; 2] = [FIRST, SECOND];

const FIRST: &str = "
CREATE TABLE source (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL UNIQUE,
    account_id INTEGER REFERENCES account(id) ON DELETE CASCADE, -- who it is for; NULL: everyone
    market    TEXT,                  -- for names that do not say
    login     BLOB,                  -- xtream::Login, encrypted; NULL: imported from a file
    streams   INTEGER NOT NULL DEFAULT 1, -- allowed at the same time
    refreshed INTEGER,
    error     TEXT                   -- why the last refresh failed
);
CREATE TABLE entry (
    id        INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL,
    remote_id TEXT NOT NULL,
    data      TEXT NOT NULL,         -- Entry, as received
    UNIQUE (source_id, kind, remote_id)
);
-- What a source says about one film or series when asked. Survives a refresh.
CREATE TABLE answer (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    fetched  INTEGER NOT NULL,
    details  TEXT NOT NULL,          -- entry::Details
    episodes TEXT NOT NULL           -- [entry::Episode]
);
CREATE TABLE programme (
    id        INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    guide     TEXT NOT NULL,
    start     INTEGER NOT NULL,
    stop      INTEGER NOT NULL,
    data      TEXT NOT NULL,         -- entry::Programme
    UNIQUE (guide, start, source_id)
);
CREATE VIRTUAL TABLE programme_search
    USING fts5 (name, content = '', contentless_delete = 1, detail = none, tokenize = \"unicode61 remove_diacritics 0\");
CREATE TRIGGER programme_gone AFTER DELETE ON programme
    BEGIN DELETE FROM programme_search WHERE rowid = old.id; END;
CREATE TABLE setting (
    name  TEXT PRIMARY KEY,
    value BLOB NOT NULL              -- encrypted
) WITHOUT ROWID;
-- What the metadata service said, and when: it may not be kept for long.
CREATE TABLE known (
    kind     TEXT NOT NULL,
    tmdb     INTEGER NOT NULL,
    language TEXT NOT NULL,
    fetched  INTEGER NOT NULL,
    data     TEXT,                   -- identify::Known; NULL: no such ID
    PRIMARY KEY (kind, tmdb)
);
CREATE TABLE season (
    tmdb     INTEGER NOT NULL,
    number   INTEGER NOT NULL,
    language TEXT NOT NULL,
    fetched  INTEGER NOT NULL,
    data     TEXT NOT NULL,          -- [tmdb::Episode]
    PRIMARY KEY (tmdb, number)
);
-- Names to look for in the metadata service, for lack of a good ID.
CREATE TABLE lookup (
    kind    TEXT NOT NULL,
    key     TEXT NOT NULL,
    year    INTEGER NOT NULL,
    name    TEXT NOT NULL,
    fetched INTEGER,                 -- NULL: not yet
    PRIMARY KEY (kind, key, year)
) WITHOUT ROWID;
-- The real length of films, seen when they were played.
CREATE TABLE measured (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    seconds  INTEGER NOT NULL
);

-- Computed from the tables above, and rebuilt whenever they change.
CREATE TABLE title (
    rowid    INTEGER PRIMARY KEY,
    id       TEXT NOT NULL UNIQUE,   -- identify::Identity
    kind     TEXT NOT NULL,
    name     TEXT NOT NULL,
    key      TEXT NOT NULL,
    year     INTEGER,
    market   TEXT,
    event    INTEGER NOT NULL,
    adult    INTEGER NOT NULL,
    guide    TEXT,
    image    TEXT,
    added    INTEGER NOT NULL,
    position INTEGER NOT NULL,       -- the order chosen by the sources
    details  TEXT NOT NULL,          -- entry::Details
    shared   INTEGER NOT NULL,       -- some version is for everyone
    children INTEGER NOT NULL,       -- known to be for them; channels never are
    votes    INTEGER NOT NULL,       -- how well known it is
    versions INTEGER NOT NULL
);
CREATE INDEX title_recent ON title (kind, event, year DESC, added DESC);
CREATE INDEX title_name ON title (kind, event, key);
CREATE INDEX title_guide ON title (guide) WHERE guide IS NOT NULL;
CREATE TABLE title_genre (
    genre TEXT NOT NULL,
    title INTEGER NOT NULL REFERENCES title(rowid) ON DELETE CASCADE,
    PRIMARY KEY (genre, title)
) WITHOUT ROWID;
CREATE INDEX genre_title ON title_genre (title);
CREATE TABLE version (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    title_id TEXT NOT NULL,
    owner    INTEGER,                -- the account of its source
    data     TEXT NOT NULL,          -- Version
    rank     INTEGER NOT NULL
);
CREATE INDEX version_title ON version (title_id, rank);
CREATE VIRTUAL TABLE title_search USING fts5 (names, people, tokenize = \"unicode61 remove_diacritics 0\");

CREATE TABLE account (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    name     TEXT NOT NULL,
    key      TEXT NOT NULL UNIQUE,   -- of the name, as text::key makes it
    password TEXT NOT NULL,          -- its Argon2 hash
    kind     TEXT NOT NULL           -- accounts::AccountKind
);
CREATE UNIQUE INDEX account_admin ON account(kind) WHERE kind = 'admin';
-- Signed-in devices, by the SHA-256 of their cookie.
CREATE TABLE device (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    token      BLOB NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    added      INTEGER NOT NULL,
    seen       INTEGER NOT NULL
);
CREATE TABLE profile (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    name     TEXT NOT NULL,
    colour   INTEGER NOT NULL,       -- index in the apps' palette
    language TEXT NOT NULL,          -- of the interface
    market   TEXT NOT NULL,          -- whose channels come first
    child    INTEGER NOT NULL,       -- only sees what is for children
    pin      TEXT,                   -- its Argon2 hash, to keep others out
    original INTEGER NOT NULL        -- prefers the original sound
);
-- entry_id remembers what was played, to find the title again if better
-- matching gives it another identity.
CREATE TABLE watch (
    profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
    title_id   TEXT NOT NULL,
    season     INTEGER NOT NULL,     -- 0 for a film
    number     INTEGER NOT NULL,
    entry_id   INTEGER NOT NULL,
    position   INTEGER NOT NULL,     -- seconds
    duration   INTEGER NOT NULL,
    updated    INTEGER NOT NULL,
    PRIMARY KEY (profile_id, title_id, season, number)
) WITHOUT ROWID;
CREATE TABLE favourite (
    profile_id INTEGER NOT NULL REFERENCES profile(id) ON DELETE CASCADE,
    title_id   TEXT NOT NULL,
    entry_id   INTEGER NOT NULL,
    added      INTEGER NOT NULL,
    PRIMARY KEY (profile_id, title_id)
) WITHOUT ROWID;
";

const SECOND: &str = "
-- What is in the file of a film, or in those of a series.
CREATE TABLE file (
    entry_id INTEGER PRIMARY KEY REFERENCES entry(id) ON DELETE CASCADE,
    played   INTEGER NOT NULL,       -- seen by us, and not only declared
    data     TEXT NOT NULL           -- entry::Technical
);
-- Sources are asked again, now that this is kept.
UPDATE answer SET fetched = 0;
-- A channel is not something to finish.
DELETE FROM watch WHERE title_id LIKE 'live:%';

-- Lists of the metadata service: what is popular now, what is like a title.
CREATE TABLE list (
    name    TEXT PRIMARY KEY,
    fetched INTEGER NOT NULL,
    data    TEXT NOT NULL            -- [title.id], best first
) WITHOUT ROWID;
-- The streaming platforms of a country, and what they offer.
CREATE TABLE platform (
    region   TEXT NOT NULL,
    id       INTEGER NOT NULL,
    name     TEXT NOT NULL,
    logo     TEXT,
    members  TEXT NOT NULL,          -- its numbers in the metadata service: [id]
    position INTEGER NOT NULL,
    fetched  INTEGER,                -- NULL: not yet
    PRIMARY KEY (region, id)
) WITHOUT ROWID;
CREATE TABLE offer (
    region   TEXT NOT NULL,
    platform INTEGER NOT NULL,
    title_id TEXT NOT NULL,
    rank     INTEGER NOT NULL,       -- the most popular first
    PRIMARY KEY (region, platform, title_id)
) WITHOUT ROWID;
-- The platforms in the order this person likes: [platform.id].
ALTER TABLE profile ADD COLUMN platforms TEXT NOT NULL DEFAULT '[]';
CREATE INDEX offer_title ON offer (title_id, region);
CREATE INDEX title_votes ON title (kind, event, votes DESC);
";

/// On the connection that reads, these names stand for what the viewer may see,
/// so that no question can forget it. The server itself sees everything.
const VIEWS: &str = "
CREATE TEMP VIEW version AS SELECT * FROM main.version v
    WHERE (viewer() IS NULL OR owner IS NULL OR owner = viewer())
        AND (NOT child() OR EXISTS (SELECT 1 FROM main.title t WHERE t.id = v.title_id AND t.children));
CREATE TEMP VIEW title AS SELECT * FROM main.title t
    WHERE (viewer() IS NULL OR shared
        OR EXISTS (SELECT 1 FROM main.version v WHERE v.title_id = t.id AND v.owner = viewer()))
        AND (NOT child() OR children);
";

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
    /// From a source that is only for this account.
    #[serde(default)]
    pub personal: bool,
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
    pub catchup_days: u16,
    pub doubt: Option<Doubt>,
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

struct Row {
    entry_id: i64,
    source: String,
    owner: Option<i64>,
    entry: Entry,
    facts: Facts,
    /// Measured length.
    seconds: Option<u32>,
}

/// The part of a title that the metadata service improves.
pub(crate) struct Shown {
    pub name: String,
    pub year: Option<u16>,
    image: Option<String>,
    adult: bool,
    for_children: bool,
    votes: u32,
    details: Details,
    genres: BTreeSet<String>,
}

impl Shown {
    pub fn load(tx: &Transaction, id: &str) -> Result<Option<(i64, Shown)>> {
        let mut stmt =
            tx.prepare_cached("SELECT rowid, name, year, image, adult, votes, details FROM title WHERE id = ?1")?;
        let found = stmt
            .query_row([id], |r| {
                let shown = Shown {
                    name: r.get(1)?,
                    year: r.get(2)?,
                    image: r.get(3)?,
                    adult: r.get(4)?,
                    for_children: false,
                    votes: r.get(5)?,
                    details: Details::default(),
                    genres: BTreeSet::new(),
                };
                Ok((r.get::<_, i64>(0)?, shown, r.get::<_, String>(6)?))
            })
            .optional()?;
        let Some((rowid, mut shown, details)) = found else { return Ok(None) };
        shown.details = json(&details)?;
        let mut genres = tx.prepare_cached("SELECT genre FROM title_genre WHERE title = ?1")?;
        shown.genres = genres.query_map([rowid], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(Some((rowid, shown)))
    }

    /// The metadata service knows better than the sources.
    pub fn learn(&mut self, known: &Known) {
        let about = &known.about;
        self.name.clone_from(&known.titles[0]);
        self.year = known.year.or(self.year);
        self.image = about.image.clone().or(self.image.take());
        self.adult |= about.adult;
        self.for_children = about.for_children;
        self.votes = about.votes;
        let mut details = about.details.clone();
        details.complete_with(&self.details);
        details.plot = details.plot.or(about.english_plot.clone());
        self.details = details;
        if !about.details.genres.is_empty() {
            self.genres.retain(|g| !tmdb::has_genre(g));
            self.genres.extend(about.details.genres.iter().cloned());
        }
    }

    /// `names` are found by a search, besides those that the title had.
    pub fn save(&self, tx: &Transaction, rowid: i64, names: impl IntoIterator<Item = String>) -> Result<()> {
        let names: Vec<String> = names.into_iter().collect();
        let people: Vec<String> = self.details.people().map(text::key).collect();
        tx.prepare_cached(
            "INSERT OR REPLACE INTO title_search (rowid, names, people)
             VALUES (?1, coalesce((SELECT names || ' | ' FROM title_search WHERE rowid = ?1), '') || ?2, ?3)",
        )?
        .execute(params![rowid, names.join(" | "), people.join(" | ")])?;
        tx.prepare_cached(
            "UPDATE title SET name = ?2, key = ?3, year = ?4, image = ?5, adult = ?6, votes = ?7, details = ?8, children = ?9
             WHERE rowid = ?1",
        )?
        .execute(params![
            rowid,
            self.name,
            text::key(&self.name),
            self.year,
            self.image,
            self.adult,
            self.votes,
            serde_json::to_string(&self.details)?,
            self.for_children && !self.adult
        ])?;
        tx.prepare_cached("DELETE FROM title_genre WHERE title = ?1")?.execute([rowid])?;
        let mut put = tx.prepare_cached("INSERT INTO title_genre (genre, title) VALUES (?1, ?2)")?;
        for genre in &self.genres {
            put.execute(params![genre, rowid])?;
        }
        Ok(())
    }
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
        let reader = Self::prepare(Path::new(path), self.rules.clone(), self.safe.clone(), self.folder.clone())?;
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

    fn prepare(path: &Path, rules: Arc<Rules>, safe: Safe, folder: Option<Arc<TempDir>>) -> Result<Store> {
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(20))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "foreign_keys", true)?;
        let made: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if made > STEPS.len() {
            bail!("this catalogue was made by a newer version ({made})");
        }
        for (step, sql) in STEPS.iter().enumerate().skip(made) {
            db.execute_batch(&format!("BEGIN; {sql} PRAGMA user_version = {}; COMMIT;", step + 1))?;
        }
        Ok(Store { db, rules, safe, viewer: Arc::default(), folder })
    }

    /// Who the next answers are for: someone, or the server itself.
    pub(crate) fn read_for(&self, viewer: Option<Viewer>) {
        *self.viewer.lock().unwrap() = viewer;
    }

    /// Makes `entries` the current content of a source, all or nothing. The
    /// previous content stays if anything goes wrong.
    pub fn import(&mut self, source: &str, market: Option<&str>, entries: &[Entry], allow_drop: bool) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO source (name, market) VALUES (?1, ?2) ON CONFLICT (name) DO UPDATE SET market = ?2",
            params![source, market],
        )?;
        let source_id: i64 = tx.query_row("SELECT id FROM source WHERE name = ?1", [source], |r| r.get(0))?;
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

    pub fn remove_source(&mut self, source: &str) -> Result<()> {
        let tx = self.db.transaction()?;
        if tx.execute("DELETE FROM source WHERE name = ?1", [source])? == 0 {
            bail!("no source named {source}");
        }
        rebuild(&tx, &self.rules)?;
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
        let mut stmt = self.db.prepare_cached("SELECT data FROM version WHERE title_id = ?1 ORDER BY rank")?;
        let rows = stmt.query_map([title_id], |r| r.get::<_, String>(0))?;
        rows.map(|r| json(&r?)).collect()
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
                    titles: one("SELECT count(*) FROM title WHERE kind = ?1")?,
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

/// Best version first: quality, then declared over labelled, then bitrate.
fn better_first(a: &Version, b: &Version) -> std::cmp::Ordering {
    let rank = |v: &Version| (v.quality, v.quality_from, v.kbps);
    rank(b).cmp(&rank(a)).then_with(|| (&a.source, &a.name).cmp(&(&b.source, &b.name)))
}

pub(crate) fn rebuild(tx: &Transaction, rules: &Rules) -> Result<()> {
    let reference: Reference = {
        let mut reference = Reference::default();
        let mut stmt = tx.prepare("SELECT kind, tmdb, data FROM known")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let data: Option<String> = r.get(2)?;
            reference.insert(kind_of(&r.get::<_, String>(0)?), r.get(1)?, data.map(|d| json(&d)).transpose()?);
        }
        reference
    };
    tx.execute_batch("DELETE FROM version; DELETE FROM title_genre; DELETE FROM title; DELETE FROM title_search;")?;
    for kind in Kind::ALL {
        let rows = load(tx, "e.kind", kind.as_str(), rules)?;
        let matches: Vec<Match> = match kind {
            Kind::Live => rows.iter().map(|r| identify::channel(&r.facts)).collect(),
            _ => {
                let claims: Vec<_> = rows.iter().map(|r| (&r.facts, r.entry.tmdb)).collect();
                identify::titles(kind, &claims, &reference)
            }
        };
        let mut put = tx.prepare("INSERT OR IGNORE INTO lookup (kind, key, year, name) VALUES (?1, ?2, ?3, ?4)")?;
        for (row, m) in rows.iter().zip(&matches) {
            let unclear = matches!(m.identity, Identity::Name(..)) || m.doubt == Some(Doubt::OtherTitle);
            if let (true, Some(year)) = (unclear && !row.facts.key.is_empty(), row.facts.year) {
                put.execute(params![kind.as_str(), row.facts.key, year, row.facts.title])?;
            }
        }
        save(tx, kind, &rows, &matches, &reference)?;
    }
    // Better matching can change the identity of what people watched.
    for table in ["watch", "favourite"] {
        tx.execute_batch(&format!(
            "UPDATE OR REPLACE {table} SET title_id = v.title_id FROM version v
             WHERE v.entry_id = {table}.entry_id AND v.title_id <> {table}.title_id
               AND {table}.title_id NOT IN (SELECT id FROM title)"
        ))?;
    }
    set_apart(tx)
}

/// A channel with the name of a programme that another one shows, and nothing
/// known about its own, carries only that show: it is not one of the general
/// channels, whatever its category says. To call when channels or programmes
/// change.
pub(crate) fn set_apart(tx: &Transaction) -> Result<()> {
    // Elsewhere, the same name can be a true channel.
    let mut true_channels = BTreeSet::new();
    let mut unknown = HashMap::new();
    let mut stmt = tx.prepare(
        "SELECT t.rowid, t.name, t.market, EXISTS (SELECT 1 FROM programme p WHERE p.guide = t.guide),
             EXISTS (SELECT 1 FROM title_genre g WHERE g.title = t.rowid AND g.genre <> 'general')
         FROM title t WHERE t.kind = 'live' AND NOT t.event",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let key = text::key(&r.get::<_, String>(1)?);
        match (r.get(3)?, r.get(4)?) {
            (true, _) => _ = true_channels.insert(key),
            (false, false) => _ = unknown.insert((r.get::<_, Option<String>>(2)?, key), r.get::<_, i64>(0)?),
            // Among the channels for children or about sport, it is well placed.
            (false, true) => {}
        }
    }
    unknown.retain(|(_, key), _| !true_channels.contains(key));
    let mut stmt = tx.prepare(
        "SELECT DISTINCT t.market, p.data ->> 'title' FROM programme p JOIN title t ON t.guide = p.guide AND NOT t.event",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        if let Some(channel) = unknown.remove(&(r.get(0)?, text::key(&r.get::<_, String>(1)?))) {
            tx.execute("DELETE FROM title_genre WHERE title = ?1", [channel])?;
            tx.execute("INSERT INTO title_genre (genre, title) VALUES ('nonstop', ?1)", [channel])?;
        }
    }
    Ok(())
}

/// The entries of which this column has this value.
fn load(db: &Connection, column: &str, value: impl ToSql, rules: &Rules) -> Result<Vec<Row>> {
    let mut stmt = db.prepare(&format!(
        "SELECT e.id, s.name, s.market, e.data, a.details, m.seconds, s.account_id, f.data
         FROM entry e JOIN source s ON s.id = e.source_id LEFT JOIN answer a ON a.entry_id = e.id
         LEFT JOIN measured m ON m.entry_id = e.id LEFT JOIN file f ON f.entry_id = e.id
         WHERE {column} = ?1 ORDER BY e.id"
    ))?;
    let mut rows = stmt.query([value])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let mut entry: Entry = json(&r.get::<_, String>(3)?).context("stored entry")?;
        if let Some(file) = r.get::<_, Option<String>>(7)? {
            entry.technical = Some(json(&file).context("stored file")?);
        }
        if let Some(answer) = r.get::<_, Option<String>>(4)? {
            let mut details: Details = json(&answer).context("stored details")?;
            details.complete_with(&entry.details.take().unwrap_or_default());
            entry.details = Some(details);
        }
        let market: Option<String> = r.get(2)?;
        if let Reading::Item(facts) = read::read(&entry, rules, market.as_deref()) {
            out.push(Row {
                entry_id: r.get(0)?,
                source: r.get(1)?,
                owner: r.get(6)?,
                entry,
                facts,
                seconds: r.get(5)?,
            });
        }
    }
    Ok(out)
}

fn save(tx: &Transaction, kind: Kind, rows: &[Row], matches: &[Match], reference: &Reference) -> Result<()> {
    let misused = identify::misused_guides(rows.iter().filter_map(|r| Some((r.entry.guide.as_deref()?, &r.facts))));
    let mut groups: BTreeMap<&Identity, Vec<usize>> = BTreeMap::new();
    for (i, m) in matches.iter().enumerate() {
        groups.entry(&m.identity).or_default().push(i);
    }
    let mut put_title = tx.prepare(
        "INSERT INTO title (id, kind, name, key, year, market, event, adult, guide, added, position, details, shared, children, votes, versions)
         VALUES (?1, ?2, '', '', NULL, ?3, ?4, 0, ?5, ?6, ?7, '', ?8, 0, 0, ?9)",
    )?;
    let mut put_version =
        tx.prepare("INSERT INTO version (entry_id, title_id, owner, data, rank) VALUES (?1, ?2, ?3, ?4, ?5)")?;

    for (identity, members) in groups {
        let known = match identity {
            Identity::Tmdb(kind, id) => reference.get(*kind, *id),
            _ => None,
        };
        // Entries we doubt must not name the title.
        let sure: Vec<&Row> = members.iter().filter(|&&i| matches[i].doubt.is_none()).map(|&i| &rows[i]).collect();
        let naming: Vec<&Row> = if sure.is_empty() { members.iter().map(|&i| &rows[i]).collect() } else { sure };
        let most = |f: &dyn Fn(&Row) -> Option<String>| -> Option<String> {
            let values: Vec<String> = naming.iter().filter_map(|r| f(r)).collect();
            identify::best_name(values.iter().map(String::as_str)).map(str::to_owned)
        };
        // A film is not tied to a market, its versions are.
        let market = if kind == Kind::Live { naming[0].facts.market.clone() } else { None };
        let guide = most(&|r| r.entry.guide.clone().filter(|g| !misused.contains(g)));
        let mut details = Details::default();
        for described in naming.iter().filter_map(|r| r.entry.details.as_ref()) {
            details.complete_with(described);
        }
        let mut shown = Shown {
            name: most(&|r| Some(r.facts.title.clone())).expect("a title has at least one entry"),
            year: most(&|r| Some(r.facts.year?.to_string())).and_then(|y| y.parse().ok()),
            image: most(&|r| r.entry.image.clone()),
            adult: members.iter().any(|&i| rows[i].facts.adult),
            for_children: false,
            votes: 0,
            details,
            genres: naming.iter().flat_map(|r| &r.facts.genres).cloned().collect(),
        };
        if let Some(known) = known {
            shown.learn(known);
        }
        let id = identity.to_string();
        put_title.execute(params![
            id,
            kind.as_str(),
            market,
            members.iter().any(|&i| rows[i].facts.event),
            guide,
            members.iter().filter_map(|&i| rows[i].entry.added).min().unwrap_or(0),
            members.iter().map(|&i| rows[i].entry_id).min(),
            members.iter().any(|&i| rows[i].owner.is_none()),
            members.len(),
        ])?;
        let rowid = tx.last_insert_rowid();
        let mut names: BTreeSet<String> = members.iter().map(|&i| rows[i].facts.key.clone()).collect();
        names.extend(known.iter().flat_map(|k| &k.titles).map(|t| text::key(t)));
        shown.save(tx, rowid, names)?;

        let minutes = known.and_then(|k| k.about.details.minutes);
        let doubt = |i: usize| {
            let length = minutes.zip(rows[i].seconds).filter(|(m, s)| identify::is_other_length(*m, *s));
            matches[i].doubt.or(length.map(|_| Doubt::OtherLength))
        };
        let mut versions: Vec<Version> = members.iter().map(|&i| version(&rows[i], doubt(i))).collect();
        versions.sort_by(|a, b| better_first(a, b).then(a.id.cmp(&b.id)));
        let owner: HashMap<i64, i64> =
            members.iter().filter_map(|&i| Some((rows[i].entry_id, rows[i].owner?))).collect();
        for (rank, v) in versions.iter().enumerate() {
            put_version.execute(params![v.id, id, owner.get(&v.id), serde_json::to_string(v)?, rank])?;
        }
    }
    Ok(())
}

/// Describes one version again, without waiting for everything to be matched.
fn read_again(tx: &Transaction, entry: i64, rules: &Rules) -> Result<()> {
    let known = "SELECT title_id, data FROM version WHERE entry_id = ?1";
    let known = tx.query_row(known, [entry], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional()?;
    let (Some((title, before)), Some(row)) = (known, load(tx, "e.id", entry, rules)?.pop()) else { return Ok(()) };
    let mut versions: Vec<Version> = {
        let mut others = tx.prepare_cached("SELECT data FROM version WHERE title_id = ?1 AND entry_id <> ?2")?;
        let others = others.query_map(params![title, entry], |r| r.get::<_, String>(0))?;
        others.map(|v| json(&v?)).collect::<Result<_>>()?
    };
    versions.push(version(&row, json::<Version>(&before)?.doubt));
    versions.sort_by(|a, b| better_first(a, b).then(a.id.cmp(&b.id)));
    let mut put = tx.prepare_cached("UPDATE version SET data = ?2, rank = ?3 WHERE entry_id = ?1")?;
    for (rank, v) in versions.iter().enumerate() {
        put.execute(params![v.id, serde_json::to_string(v)?, rank])?;
    }
    Ok(())
}

fn version(row: &Row, doubt: Option<Doubt>) -> Version {
    let technical = row.entry.technical.clone().unwrap_or_default();
    // Declared details of a cover picture say nothing about the film.
    let real = matches!(row.facts.quality, Some((_, Evidence::Declared)));
    Version {
        id: row.entry_id,
        source: row.source.clone(),
        personal: row.owner.is_some(),
        name: row.entry.name.clone(),
        category: row.entry.category.clone(),
        market: row.facts.market.clone(),
        quality: row.facts.quality.map(|(q, _)| q),
        quality_from: row.facts.quality.map(|(_, e)| e),
        hdr: row.facts.hdr,
        subtitled: row.facts.subtitled,
        multi_audio: row.facts.multi_audio,
        video_codec: technical.video_codec.filter(|_| real),
        audio_codec: technical.audio_codec,
        audio_channels: technical.audio_channels,
        kbps: technical.kbps.filter(|_| real),
        languages: technical.languages,
        catchup_days: row.entry.catchup_days,
        doubt,
    }
}
