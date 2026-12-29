//! What people keep on their devices. The server gets the file from the source
//! once, makes one that a device can play by itself, and the device copies that.

pub mod copies;

use crate::accounts::profiles::Watch;
use crate::catalogue::entry::Kind;
use crate::catalogue::rules::Quality;
use crate::playback::{quality, suits};
use crate::sources::Origin;
use crate::store::{DAY, Store, Viewer, json, kind_of, now};
use anyhow::{Context, Result};
use rand::distr::{Alphanumeric, SampleString};
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use utoipa::ToSchema;

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewDownload {
    pub profile: i64,
    /// The random name that the device also plays under.
    pub player: String,
    pub title: String,
    /// The one to keep. An episode it does not have comes from one like it.
    pub version: i64,
    /// For episodes.
    pub season: Option<u16>,
    /// Those of the season.
    #[serde(default)]
    pub numbers: Vec<u16>,
}

/// What a device has, told to learn what it may keep.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct OnDevice {
    pub profile: i64,
    pub player: String,
    /// Those whose files arrived: the server does not need its own any more.
    #[serde(default)]
    pub received: Vec<String>,
}

/// A film or an episode that a device keeps, or will. Its files are
/// `film.mp4`, `playing.json` (a `Playing`), both at `/api/downloads/<id>/`.
/// They can be asked for at once: the answer comes when they are there.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Download {
    pub id: String,
    pub title: String,
    /// 0 for a film.
    pub season: u16,
    pub number: u16,
    pub version: i64,
    pub quality: Quality,
    pub state: DownloadState,
    /// How much of it the server has got from the source, from 0 to 1.
    pub share: f64,
    /// Of its file in bytes, once it is known.
    pub size: Option<u64>,
    /// How far this person got.
    pub watched: Option<Watch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadState {
    /// For its turn, or until nobody watches.
    Waiting,
    Fetching,
    /// The server has it all, and puts it in one file.
    Preparing,
    /// The device can copy it.
    Ready,
    /// The device has it.
    Received,
    /// There is no room for it on the server.
    Full,
    /// The source does not deliver it.
    Unavailable,
}

/// A file that some device waits for.
pub struct Wanted {
    pub key: String,
    /// The version it belongs to.
    pub version: i64,
    pub origin: Origin,
}

/// How long the server keeps a file for a device that says nothing. It may have
/// arrived there meanwhile, so what was asked for is not forgotten.
const WAITS_FOR: i64 = 7 * DAY;
/// How precisely it knows when a device last asked.
const SEEN_EVERY: i64 = 3600;

/// Names the folder of a file, which several devices may want.
fn key(source: i64, kind: Kind, remote_id: &str) -> String {
    let digest = Sha256::digest(format!("{source} {} {remote_id}", kind.as_str()));
    digest.iter().take(12).fold(String::new(), |mut key, byte| {
        write!(key, "{byte:02x}").expect("a string takes everything");
        key
    })
}

/// What the rows below are read from: only what its person may still use.
const ALLOWED: &str = "download d JOIN source s ON s.id = d.source_id JOIN profile p ON p.id = d.profile_id
    AND (s.account_id IS NULL OR s.account_id = p.account_id)";

/// A download, with the name of its file.
fn download(r: &Row) -> rusqlite::Result<(Download, String)> {
    let (season, number) = (r.get("season")?, r.get("number")?);
    let watched = match r.get::<_, Option<u32>>("position")? {
        Some(position) => Some(Watch { season, number, position, duration: r.get("duration")? }),
        None => None,
    };
    let quality = r.get::<_, String>("quality")?;
    let download = Download {
        id: r.get("id")?,
        title: r.get("title_id")?,
        season,
        number,
        version: r.get("entry_id")?,
        quality: json(&quality).expect("written by us"),
        state: if r.get("received")? { DownloadState::Received } else { DownloadState::Waiting },
        share: 0.0,
        size: None,
        watched,
    };
    let kind = kind_of(&r.get::<_, String>("kind")?);
    Ok((download, key(r.get("source_id")?, kind, &r.get::<_, String>("remote_id")?)))
}

impl Store {
    /// Notes what a device wants to keep. What it asks for again starts anew,
    /// unless it is on its way already. Nothing if no source has it.
    pub fn add_downloads(&mut self, viewer: Viewer, n: &NewDownload) -> Result<Vec<String>> {
        let person = self.profile(n.profile)?.context("no such profile")?.profile;
        let mut versions = self.versions(&n.title)?;
        let wished = versions.iter().find(|v| v.id == n.version).cloned();
        let Some(wished) = wished else { return Ok(Vec::new()) };
        versions.sort_by_key(|v| {
            let like = |market, original| suits(v, market, original);
            let other = (v.market != wished.market, v.subtitled != wished.subtitled, quality(v) != quality(&wished));
            (v.id != wished.id, v.doubt.is_some(), other, like(&person.market, person.original))
        });
        let episodes = self.source_episodes(&n.title)?;
        let files: Vec<(u16, u16)> = match n.season {
            Some(season) => n.numbers.iter().map(|number| (season, *number)).collect(),
            None => vec![(0, 0)],
        };
        let tx = self.db.transaction()?;
        let mut ids = Vec::new();
        for (season, number) in files {
            for v in &versions {
                let row = tx
                    .prepare_cached(
                        "SELECT s.id, e.kind, e.remote_id, e.data ->> 'extension' FROM entry e
                         JOIN source s ON s.id = e.source_id
                         WHERE e.id = ?1 AND s.login IS NOT NULL AND (s.account_id IS NULL OR s.account_id = ?2)",
                    )?
                    .query_row([v.id, viewer.account], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get(3)?))
                    })
                    .optional()?;
                let Some((source, kind, mut remote_id, mut extension)) = row else { continue };
                if n.season.is_some() {
                    let file =
                        episodes.iter().find(|(entry, e)| *entry == v.id && (e.season, e.number) == (season, number));
                    let Some((_, e)) = file else { continue };
                    (remote_id, extension) = (e.remote_id.clone(), e.extension.clone());
                }
                let place = params![n.player, n.profile, n.title, season, number];
                let known: Option<(String, i64, bool)> = tx
                    .prepare_cached(
                        "SELECT id, entry_id, received FROM download
                         WHERE player = ?1 AND profile_id = ?2 AND title_id = ?3 AND season = ?4 AND number = ?5",
                    )?
                    .query_row(place, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?;
                if let Some((id, _, false)) = known.filter(|(_, entry, _)| *entry == v.id) {
                    ids.push(id);
                    break;
                }
                let id = Alphanumeric.sample_string(&mut rand::rng(), 24);
                tx.prepare_cached(
                    "INSERT OR REPLACE INTO download (id, profile_id, player, source_id, entry_id, kind, remote_id,
                         extension, quality, title_id, season, number, added, seen)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
                )?
                .execute(params![
                    id,
                    n.profile,
                    n.player,
                    source,
                    v.id,
                    kind,
                    remote_id,
                    extension,
                    serde_json::to_string(&quality(v))?,
                    n.title,
                    season,
                    number,
                    now()
                ])?;
                ids.push(id);
                break;
            }
        }
        tx.commit()?;
        Ok(ids)
    }

    /// What this person keeps on a device, each with the name of its file.
    pub fn downloads(&self, profile: i64, player: &str) -> Result<Vec<(Download, String)>> {
        let mut stmt = self.db.prepare_cached(&format!(
            "SELECT d.*, w.position, w.duration FROM {ALLOWED} LEFT JOIN watch w ON w.profile_id = d.profile_id
                 AND w.title_id = d.title_id AND w.season = d.season AND w.number = d.number
             WHERE d.profile_id = ?1 AND d.player = ?2 ORDER BY d.added, d.season, d.number"
        ))?;
        let downloads = stmt.query_map(params![profile, player], download)?;
        Ok(downloads.collect::<rusqlite::Result<_>>()?)
    }

    /// One of an account, whose person it is, and the name of its file.
    pub fn download(&self, account: i64, id: &str) -> Result<Option<(Download, i64, String)>> {
        let mut stmt = self.db.prepare_cached(&format!(
            "SELECT d.*, NULL AS position, NULL AS duration FROM {ALLOWED} WHERE d.id = ?1 AND p.account_id = ?2"
        ))?;
        let found = stmt
            .query_row(params![id, account], |r| {
                let (download, key) = download(r)?;
                Ok((download, r.get("profile_id")?, key))
            })
            .optional()?;
        Ok(found)
    }

    /// Hears from a device: what it has, and that it is still there.
    pub fn hear_from(&mut self, kept: &OnDevice) -> Result<()> {
        let tx = self.db.transaction()?;
        for id in &kept.received {
            tx.prepare_cached("UPDATE download SET received = 1 WHERE id = ?1 AND profile_id = ?2 AND received = 0")?
                .execute(params![id, kept.profile])?;
        }
        tx.execute(
            "UPDATE download SET seen = ?3 WHERE player = ?1 AND profile_id = ?2 AND seen < ?3 - ?4",
            params![kept.player, kept.profile, now(), SEEN_EVERY],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// False if the account has no such download.
    pub fn remove_download(&self, account: i64, id: &str) -> Result<bool> {
        let sql = "DELETE FROM download WHERE id = ?1
             AND profile_id IN (SELECT id FROM profile WHERE account_id = ?2)";
        Ok(self.db.execute(sql, params![id, account])? > 0)
    }

    /// The files that devices wait for, those asked for first at the front.
    fn files_wanted(&self) -> Result<Vec<Wanted>> {
        let mut stmt = self.db.prepare_cached(&format!(
            "SELECT d.*, s.name AS source, s.streams, s.login FROM {ALLOWED}
             WHERE NOT d.received AND d.seen > ?1 AND s.login IS NOT NULL ORDER BY d.added, d.season, d.number"
        ))?;
        let rows = stmt.query_map([now() - WAITS_FOR], |r| {
            let kind = kind_of(&r.get::<_, String>("kind")?);
            let origin = Origin {
                source: r.get("source")?,
                streams: r.get("streams")?,
                login: None,
                kind,
                remote_id: r.get("remote_id")?,
                extension: r.get("extension")?,
            };
            let key = key(r.get("source_id")?, kind, &origin.remote_id);
            Ok((Wanted { key, version: r.get("entry_id")?, origin }, r.get("login")?))
        })?;
        let mut all: Vec<Wanted> = Vec::new();
        for row in rows {
            let (mut wanted, login) = row?;
            if !all.iter().any(|other| other.key == wanted.key) {
                wanted.origin.login = self.read_login(&wanted.origin.source, login)?;
                all.push(wanted);
            }
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::rules::Rules;
    use crate::sources::NewSource;

    #[test]
    fn a_device_that_was_away_for_long_finds_its_downloads() -> Result<()> {
        let mut store = Store::temporary(Rules::default())?;
        store.save_source(&NewSource {
            name: "first".into(),
            url: "http://127.0.0.1:1".into(),
            username: "someone".into(),
            password: "not a secret".into(),
            market: None,
            streams: 1,
            account: None,
        })?;
        store.db.execute_batch(
            "INSERT INTO account (id, name, key, password, kind) VALUES (1, 'Ana', 'ana', '', 'admin');
             INSERT INTO profile (id, account_id, name, colour, language, market, child, original)
             VALUES (1, 1, 'Ana', 0, 'fr', 'fr', 0, 0);",
        )?;
        store.db.execute(
            "INSERT INTO download (id, profile_id, player, source_id, entry_id, kind, remote_id, quality, title_id,
                 season, number, added, seen)
             VALUES ('a', 1, 'phone', 1, 1, 'movie', '1', '\"hd\"', 'movie:1', 0, 0, ?1, ?1)",
            [now() - 8 * DAY],
        )?;
        assert!(store.files_wanted()?.is_empty());
        store.hear_from(&OnDevice { profile: 1, player: "phone".into(), received: Vec::new() })?;
        assert_eq!(store.downloads(1, "phone")?.len(), 1);
        assert_eq!(store.files_wanted()?.len(), 1);
        Ok(())
    }
}
