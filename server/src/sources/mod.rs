//! The subscriptions and files the catalogue comes from.

pub mod reach;
pub mod refresh;
pub mod xmltv;
pub mod xtream;

use crate::catalogue::entry::{Details, Kind, Programme};
use crate::catalogue::text;
use crate::sources::xtream::{About, Login};
use crate::store::matching::{rebuild, set_apart};
use crate::store::{DAY, Store, json, kind_of, now};
use anyhow::{Result, bail};
use rusqlite::{OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use utoipa::ToSchema;

#[derive(Clone, Deserialize, ToSchema)]
pub struct NewSource {
    pub name: String,
    /// The login. To change something else, all three can be left out.
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    /// Country of names that do not say.
    pub market: Option<String>,
    /// Streams the subscription allows at the same time.
    pub streams: u8,
    /// The accounts that may use it; everyone if there is none. Only the
    /// administrator chooses: what others add is for their account.
    #[serde(default)]
    pub accounts: Option<Vec<i64>>,
}

impl NewSource {
    /// Nothing if it is not given, or not completely.
    pub fn login(&self) -> Option<Login> {
        let [url, username, password] = [self.url.trim(), self.username.trim(), &self.password].map(str::to_owned);
        let whole = !url.is_empty() && !username.is_empty() && !password.is_empty();
        whole.then_some(Login { url, username, password, public: false })
    }
}

/// Never contains the login.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Source {
    pub id: i64,
    pub name: String,
    /// The accounts that may use it; everyone if there is none.
    pub accounts: Option<Vec<i64>>,
    pub market: Option<String>,
    pub streams: u8,
    /// Imported from a file, it can be browsed but not played.
    pub playable: bool,
    /// Unix seconds.
    pub refreshed: Option<i64>,
    pub error: Option<String>,
    pub refreshing: bool,
}

/// What came of adding or changing a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    /// Its number.
    Done(i64),
    /// Another source of the same account has this name.
    NameTaken,
    /// The account has no such source.
    Unknown,
}

/// Where a version is played from.
#[derive(Clone)]
pub struct Origin {
    pub source_id: i64,
    pub source: String,
    /// The subscription, whose streams are counted together even if several
    /// people added it.
    pub subscription: String,
    pub streams: u8,
    /// Added by an account for itself.
    pub personal: bool,
    pub login: Option<Login>,
    pub kind: Kind,
    pub remote_id: String,
    pub extension: Option<String>,
}

/// A version whose source has something to say.
pub struct Unasked {
    pub version: i64,
    pub source: i64,
    /// It never said anything yet.
    pub never: bool,
}

/// What a login is encrypted for.
fn place(owner: Option<i64>, source: &str) -> String {
    match owner {
        None => format!("source {source}"),
        Some(account) => format!("source of {account}: {source}"),
    }
}

/// Lets these accounts use a source, and no others. False if nothing changes.
fn give_access(tx: &Transaction, source: i64, owner: Option<i64>, accounts: Option<&[i64]>) -> Result<bool> {
    let who = |tx: &Transaction| -> Result<Vec<i64>> {
        let mut stmt = tx.prepare_cached("SELECT account_id FROM access WHERE source_id = ?1 ORDER BY 1")?;
        Ok(stmt.query_map([source], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    };
    let before = who(tx)?;
    tx.execute("DELETE FROM access WHERE source_id = ?1", [source])?;
    let only = owner.map(|account| vec![account]).or(accounts.map(<[i64]>::to_vec));
    match only {
        None => tx.execute("INSERT INTO access SELECT 0, ?1 UNION SELECT id, ?1 FROM account", [source])?,
        Some(only) => tx.execute(
            "INSERT INTO access SELECT id, ?1 FROM account WHERE id IN (SELECT value FROM json_each(?2))",
            params![source, serde_json::to_string(&only)?],
        )?,
    };
    Ok(before != who(tx)?)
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
    /// The login of a source, by what its row says.
    fn read_login(&self, owner: Option<i64>, source: &str, sealed: Option<Vec<u8>>) -> Result<Option<Login>> {
        let Some(sealed) = sealed else { return Ok(None) };
        let login: Login = json(&self.safe.read(&place(owner, source), &sealed)?)?;
        let login = Login { public: owner.is_some() && !self.allows_local_sources(), ..login };
        if login.public && !login.is_allowed() {
            bail!("{source}: not an address of the internet");
        }
        Ok(Some(login))
    }

    /// Those that an account added, or the administrator.
    pub fn sources(&self, owner: Option<i64>) -> Result<Vec<Source>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT *, (SELECT json_group_array(account_id) FROM access WHERE source_id = source.id) AS accounts
             FROM source WHERE account_id IS ?1 ORDER BY id",
        )?;
        let sources = stmt.query_map([owner], |r| {
            let accounts: String = r.get("accounts")?;
            let source = Source {
                id: r.get("id")?,
                name: r.get("name")?,
                accounts: None,
                market: r.get("market")?,
                streams: r.get("streams")?,
                playable: r.get::<_, Option<Vec<u8>>>("login")?.is_some(),
                refreshed: r.get("refreshed")?,
                error: r.get("error")?,
                refreshing: false,
            };
            Ok((source, accounts))
        })?;
        let mut all = Vec::new();
        for row in sources {
            let (source, accounts) = row?;
            let accounts: Vec<i64> = json(&accounts)?;
            all.push(Source { accounts: Some(accounts).filter(|a| !a.contains(&0)), ..source });
        }
        Ok(all)
    }

    /// Every source that can be read again and was not since then.
    pub fn stale_sources(&self, since: i64) -> Result<Vec<i64>> {
        let sql = "SELECT id FROM source WHERE login IS NOT NULL AND coalesce(refreshed, 0) < ?1 ORDER BY id";
        Ok(self.db.prepare_cached(sql)?.query_map([since], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// One of the administrator's.
    pub fn source_named(&self, name: &str) -> Result<Option<i64>> {
        let sql = "SELECT id FROM source WHERE account_id IS NULL AND name = ?1";
        Ok(self.db.prepare_cached(sql)?.query_row([name.trim()], |r| r.get(0)).optional()?)
    }

    /// Whether an account added this source, or the administrator.
    pub fn has_source(&self, owner: Option<i64>, id: i64) -> Result<bool> {
        let sql = "SELECT 1 FROM source WHERE id = ?1 AND account_id IS ?2";
        Ok(self.db.prepare_cached(sql)?.exists(params![id, owner])?)
    }

    /// Whether the server may read this address for what an account adds.
    pub fn accepts(&self, owner: Option<i64>, login: &Login) -> bool {
        let public = owner.is_some() && !self.allows_local_sources();
        Login { public, ..login.clone() }.is_allowed()
    }

    /// Adds a source, or changes the one with this number. Without a login, a
    /// known one stays.
    pub fn save_source(&mut self, owner: Option<i64>, id: Option<i64>, s: &NewSource) -> Result<Saved> {
        let name = s.name.trim();
        let seal = |login: &Login| self.safe.seal(&place(owner, name), &serde_json::to_string(login)?);
        let mut login = s.login().as_ref().map(seal).transpose()?;
        if let Some(id) = id {
            let mut stmt =
                self.db.prepare_cached("SELECT name, login FROM source WHERE id = ?1 AND account_id IS ?2")?;
            let known = stmt.query_row(params![id, owner], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            let Some((before, sealed)) = known else { return Ok(Saved::Unknown) };
            let (before, sealed): (String, Option<Vec<u8>>) = (before, sealed);
            login = match (login, sealed) {
                (None, Some(sealed)) if before != name => {
                    let kept = self.safe.read(&place(owner, &before), &sealed)?;
                    Some(self.safe.seal(&place(owner, name), &kept)?)
                }
                (given, sealed) => given.or(sealed),
            };
        }
        let tx = self.db.transaction()?;
        let same = "SELECT 1 FROM source WHERE name = ?1 AND account_id IS ?2 AND id IS NOT ?3";
        if tx.prepare(same)?.exists(params![name, owner, id])? {
            return Ok(Saved::NameTaken);
        }
        let saved = tx.query_row(
            "INSERT INTO source (id, name, market, login, streams, account_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET name = ?2, market = ?3, login = ?4, streams = ?5 RETURNING id",
            params![id, name, s.market, login, s.streams.max(1), owner],
            |r| r.get(0),
        )?;
        // What it already brought changes hands at once.
        if give_access(&tx, saved, owner, s.accounts.as_deref())? && id.is_some() {
            rebuild(&tx, &self.rules)?;
        }
        tx.commit()?;
        Ok(Saved::Done(saved))
    }

    /// The administrator's source of this name, which is added if there is none.
    pub(crate) fn imported_source(&mut self, name: &str, market: Option<&str>) -> Result<i64> {
        if let Some(id) = self.source_named(name)? {
            self.db.execute("UPDATE source SET market = ?2 WHERE id = ?1", params![id, market])?;
            return Ok(id);
        }
        let new = NewSource {
            name: name.to_owned(),
            url: String::new(),
            username: String::new(),
            password: String::new(),
            market: market.map(str::to_owned),
            streams: 1,
            accounts: None,
        };
        match self.save_source(None, None, &new)? {
            Saved::Done(id) => Ok(id),
            _ => bail!("{name} cannot be added"),
        }
    }

    /// False if the account, or the administrator, has no such source.
    pub fn remove_source(&mut self, owner: Option<i64>, id: i64) -> Result<bool> {
        let tx = self.db.transaction()?;
        let removed = tx.execute("DELETE FROM source WHERE id = ?1 AND account_id IS ?2", params![id, owner])? > 0;
        if removed {
            rebuild(&tx, &self.rules)?;
        }
        tx.commit()?;
        Ok(removed)
    }

    pub fn source_failed(&self, id: i64, error: &str) -> Result<()> {
        self.db.execute("UPDATE source SET error = ?2 WHERE id = ?1", params![id, error])?;
        Ok(())
    }

    /// The login of a source, if it has one.
    pub fn login(&self, id: i64) -> Result<Option<Login>> {
        let mut stmt = self.db.prepare_cached("SELECT account_id, name, login FROM source WHERE id = ?1")?;
        let found = stmt.query_row([id], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?))).optional()?;
        let Some((owner, name, sealed)) = found else { return Ok(None) };
        self.read_login(owner, &name, sealed)
    }

    /// Where a file is, by a row with the columns of its source and those of the
    /// file: `file_kind`, `remote_id` and `extension`.
    pub(crate) fn origin_of(&self, r: &Row) -> Result<Origin> {
        let (source_id, source, owner): (i64, String, Option<i64>) =
            (r.get("source_id")?, r.get("source")?, r.get("owner")?);
        let login = self.read_login(owner, &source, r.get("login")?)?;
        Ok(Origin {
            source_id,
            subscription: login.as_ref().map_or_else(|| format!("source {source_id}"), Login::subscription),
            source,
            streams: r.get("streams")?,
            personal: owner.is_some(),
            login,
            kind: kind_of(&r.get::<_, String>("file_kind")?),
            remote_id: r.get("remote_id")?,
            extension: r.get("extension")?,
        })
    }

    pub fn origin(&self, version: i64) -> Result<Option<Origin>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT s.id AS source_id, s.name AS source, s.account_id AS owner, s.streams, s.login,
                 e.kind AS file_kind, e.remote_id, e.data ->> 'extension' AS extension
             FROM entry e JOIN source s ON s.id = e.source_id WHERE e.id = ?1",
        )?;
        let mut rows = stmt.query([version])?;
        rows.next()?.map(|r| self.origin_of(r)).transpose()
    }

    /// Versions of a title whose source was not asked about it lately, the best
    /// first. Series get new episodes every day, films hardly change.
    pub fn unasked(&self, title_id: &str) -> Result<Vec<Unasked>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT v.entry_id, s.id, a.entry_id IS NULL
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
        // Only for those who may use the source that said it.
        let mut stmt = self.db.prepare_cached(
            "SELECT t.rowid, t.details FROM title t JOIN version v ON v.title_id = t.id
             WHERE v.entry_id = ?1 AND EXISTS
                 (SELECT 1 FROM sight s JOIN access a ON a.account_id = s.account_id
                  WHERE s.scope = t.scope AND a.source_id = v.source_id)",
        )?;
        let titles = stmt.query_map([version], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for (rowid, known) in titles.collect::<rusqlite::Result<Vec<_>>>()? {
            let mut known: Details = json(&known)?;
            known.complete_with(details);
            self.db.execute(
                "UPDATE title SET details = ?2 WHERE rowid = ?1",
                params![rowid, serde_json::to_string(&known)?],
            )?;
        }
        drop(stmt);
        technical.as_ref().map_or(Ok(()), |file| self.save_file(version, file, false))
    }

    /// The guide identifiers used by the channels.
    pub fn guides(&self) -> Result<HashSet<String>> {
        let mut stmt = self.db.prepare("SELECT DISTINCT guide FROM title WHERE guide IS NOT NULL")?;
        Ok(stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Replaces the past of one guide, among what this source says of it.
    pub fn set_past(&mut self, guide: &str, source: i64, programmes: &[Programme]) -> Result<()> {
        let past: Vec<_> = one_at_a_time(programmes).into_iter().filter(|p| p.stop <= now()).collect();
        let Some(first) = past.iter().map(|p| p.start).min() else { return Ok(()) };
        let tx = self.db.transaction()?;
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
    pub fn set_guide(&mut self, id: i64, programmes: &[Programme]) -> Result<()> {
        let mut first: HashMap<&str, i64> = HashMap::new();
        for p in programmes {
            first.entry(&p.guide).and_modify(|f| *f = p.start.min(*f)).or_insert(p.start);
        }
        let tx = self.db.transaction()?;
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
