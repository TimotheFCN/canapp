//! From the entries of the sources to titles and versions. Everything is
//! matched again when the sources or what the metadata service knows change; a
//! single version is described again when its file is better known.

use super::{Version, json, kind_of};
use crate::catalogue::entry::{Details, Entry, Kind};
use crate::catalogue::identify::{self, Doubt, Identity, Known, Match, Reference};
use crate::catalogue::parse::{self, Evidence, Facts, Reading};
use crate::catalogue::rules::Rules;
use crate::catalogue::text;
use crate::metadata::tmdb;
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, ToSql, Transaction, params};
use std::collections::{BTreeMap, BTreeSet, HashMap};

struct Row {
    entry_id: i64,
    source: String,
    source_id: i64,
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
    /// Each row of a title: not everyone sees it described by the same sources.
    pub fn load(tx: &Transaction, id: &str) -> Result<Vec<(i64, Shown)>> {
        let mut stmt =
            tx.prepare_cached("SELECT rowid, name, year, image, adult, votes, details FROM title WHERE id = ?1")?;
        let rows = stmt.query_map([id], |r| {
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
        })?;
        let mut genres = tx.prepare_cached("SELECT genre FROM title_genre WHERE title = ?1")?;
        let mut all = Vec::new();
        for row in rows {
            let (rowid, mut shown, details) = row?;
            shown.details = json(&details)?;
            shown.genres = genres.query_map([rowid], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            all.push((rowid, shown));
        }
        Ok(all)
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

/// Best version first: quality, then declared over labelled, then bitrate.
fn better_first(a: &Version, b: &Version) -> std::cmp::Ordering {
    let rank = |v: &Version| (v.quality, v.quality_from, v.kbps);
    rank(b).cmp(&rank(a)).then_with(|| (&a.source, &a.name).cmp(&(&b.source, &b.name)))
}

/// Which accounts see a title through which sources.
struct Sights {
    /// The sources of each account, and of those still to come.
    accounts: BTreeMap<i64, BTreeSet<i64>>,
    /// By the sources that have a title: the parts of them that someone may use,
    /// each with its scope.
    scopes: HashMap<BTreeSet<i64>, Vec<(i64, BTreeSet<i64>)>>,
    last: i64,
}

impl Sights {
    fn load(tx: &Transaction) -> Result<Sights> {
        let mut accounts: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        let mut stmt = tx.prepare("SELECT account_id, source_id FROM access")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            accounts.entry(r.get(0)?).or_default().insert(r.get(1)?);
        }
        Ok(Sights { accounts, scopes: HashMap::new(), last: 0 })
    }

    fn of(&mut self, tx: &Transaction, sources: BTreeSet<i64>) -> Result<&[(i64, BTreeSet<i64>)]> {
        if !self.scopes.contains_key(&sources) {
            let mut scopes: Vec<(i64, BTreeSet<i64>)> = Vec::new();
            for (account, theirs) in &self.accounts {
                let part: BTreeSet<i64> = sources.intersection(theirs).copied().collect();
                if part.is_empty() {
                    continue;
                }
                let scope = match scopes.iter().find(|(_, other)| *other == part) {
                    Some((scope, _)) => *scope,
                    None => {
                        self.last += 1;
                        scopes.push((self.last, part));
                        self.last
                    }
                };
                tx.execute("INSERT INTO sight (account_id, scope) VALUES (?1, ?2)", [account, &scope])?;
            }
            self.scopes.insert(sources.clone(), scopes);
        }
        Ok(&self.scopes[&sources])
    }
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
    tx.execute_batch(
        "DELETE FROM version; DELETE FROM title_genre; DELETE FROM title; DELETE FROM title_search; DELETE FROM sight;",
    )?;
    let mut sights = Sights::load(tx)?;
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
        save(tx, kind, &rows, &matches, &reference, &mut sights)?;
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
    let mut unknown: HashMap<_, Vec<i64>> = HashMap::new();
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
            (false, false) => unknown.entry((r.get::<_, Option<String>>(2)?, key)).or_default().push(r.get(0)?),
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
        for channel in unknown.remove(&(r.get(0)?, text::key(&r.get::<_, String>(1)?))).into_iter().flatten() {
            tx.execute("DELETE FROM title_genre WHERE title = ?1", [channel])?;
            tx.execute("INSERT INTO title_genre (genre, title) VALUES ('nonstop', ?1)", [channel])?;
        }
    }
    Ok(())
}

/// The entries of which this column has this value.
fn load(db: &Connection, column: &str, value: impl ToSql, rules: &Rules) -> Result<Vec<Row>> {
    let mut stmt = db.prepare(&format!(
        "SELECT e.id, s.name, s.market, e.data, a.details, m.seconds, s.id, f.data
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
        if let Reading::Item(facts) = parse::read(&entry, rules, market.as_deref()) {
            out.push(Row {
                entry_id: r.get(0)?,
                source: r.get(1)?,
                source_id: r.get(6)?,
                entry,
                facts,
                seconds: r.get(5)?,
            });
        }
    }
    Ok(out)
}

fn save(
    tx: &Transaction,
    kind: Kind,
    rows: &[Row],
    matches: &[Match],
    reference: &Reference,
    sights: &mut Sights,
) -> Result<()> {
    let misused = identify::misused_guides(rows.iter().filter_map(|r| Some((r.entry.guide.as_deref()?, &r.facts))));
    let mut groups: BTreeMap<&Identity, Vec<usize>> = BTreeMap::new();
    for (i, m) in matches.iter().enumerate() {
        groups.entry(&m.identity).or_default().push(i);
    }
    let mut put_title = tx.prepare(
        "INSERT INTO title (id, scope, kind, name, key, year, market, event, adult, guide, added, position, details, children, votes, versions)
         VALUES (?1, ?2, ?3, '', '', NULL, ?4, ?5, 0, ?6, ?7, ?8, '', 0, 0, ?9)",
    )?;
    let mut put_version =
        tx.prepare("INSERT INTO version (entry_id, title_id, source_id, data, rank) VALUES (?1, ?2, ?3, ?4, ?5)")?;

    for (identity, everyone) in groups {
        let known = match identity {
            Identity::Tmdb(kind, id) => reference.get(*kind, *id),
            _ => None,
        };
        let id = identity.to_string();
        for (scope, sources) in sights.of(tx, everyone.iter().map(|&i| rows[i].source_id).collect())? {
            let members: Vec<usize> =
                everyone.iter().copied().filter(|&i| sources.contains(&rows[i].source_id)).collect();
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
            put_title.execute(params![
                id,
                scope,
                kind.as_str(),
                market,
                members.iter().any(|&i| rows[i].facts.event),
                guide,
                members.iter().filter_map(|&i| rows[i].entry.added).min().unwrap_or(0),
                members.iter().map(|&i| rows[i].entry_id).min(),
                members.len(),
            ])?;
            let rowid = tx.last_insert_rowid();
            let mut names: BTreeSet<String> = members.iter().map(|&i| rows[i].facts.key.clone()).collect();
            names.extend(known.iter().flat_map(|k| &k.titles).map(|t| text::key(t)));
            shown.save(tx, rowid, names)?;
        }

        let minutes = known.and_then(|k| k.about.details.minutes);
        let doubt = |i: usize| {
            let length = minutes.zip(rows[i].seconds).filter(|(m, s)| identify::is_other_length(*m, *s));
            matches[i].doubt.or(length.map(|_| Doubt::OtherLength))
        };
        let mut versions: Vec<Version> = everyone.iter().map(|&i| version(&rows[i], doubt(i))).collect();
        versions.sort_by(|a, b| better_first(a, b).then(a.id.cmp(&b.id)));
        for (rank, v) in versions.iter().enumerate() {
            put_version.execute(params![v.id, id, v.source_id, serde_json::to_string(v)?, rank])?;
        }
    }
    Ok(())
}

/// Describes one version again, without waiting for everything to be matched.
pub(super) fn read_again(tx: &Transaction, entry: i64, rules: &Rules) -> Result<()> {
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
        source_id: row.source_id,
        // Said when it is read: that depends on more than the entry.
        personal: false,
        reserved: false,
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
        subtitles: technical.subtitles,
        catchup_days: row.entry.catchup_days,
        weight: 0,
        doubt,
    }
}
