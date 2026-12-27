//! The subscriptions and files the catalogue comes from.

use crate::entry::{Details, Episode, Kind, Programme};
use crate::store::{Store, json, kind_of, now};
use crate::xtream::Login;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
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
}

/// Never contains the login.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Source {
    pub name: String,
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

/// What a login is encrypted for.
fn place(source: &str) -> String {
    format!("source {source}")
}

impl Store {
    fn read_login(&self, source: &str, sealed: Option<Vec<u8>>) -> Result<Option<Login>> {
        sealed.map(|s| json(&self.safe.read(&place(source), &s)?)).transpose()
    }

    pub fn sources(&self) -> Result<Vec<Source>> {
        let mut stmt = self.db.prepare_cached("SELECT * FROM source ORDER BY id")?;
        let sources = stmt.query_map([], |r| {
            Ok(Source {
                name: r.get("name")?,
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

    pub fn save_source(&self, s: &NewSource) -> Result<()> {
        let name = s.name.trim();
        let login = Login {
            url: s.url.trim().to_owned(),
            username: s.username.trim().to_owned(),
            password: s.password.clone(),
        };
        let login = self.safe.seal(&place(name), &serde_json::to_string(&login)?)?;
        self.db.execute(
            "INSERT INTO source (name, market, login, streams) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (name) DO UPDATE SET market = ?2, login = ?3, streams = ?4",
            params![name, s.market, login, s.streams.max(1)],
        )?;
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

    /// Versions of a title whose source was not asked about it since `before`.
    pub fn unasked(&self, title_id: &str, before: i64) -> Result<Vec<i64>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT v.entry_id FROM version v JOIN entry e ON e.id = v.entry_id JOIN source s ON s.id = e.source_id
             LEFT JOIN answer a ON a.entry_id = v.entry_id
             WHERE v.title_id = ?1 AND s.login IS NOT NULL AND coalesce(a.fetched, 0) < ?2 ORDER BY v.rank",
        )?;
        Ok(stmt.query_map(params![title_id, before], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps what a source said about one film or series. The title shows it
    /// at once; its genres follow at the next refresh.
    pub fn save_answer(&self, version: i64, details: &Details, episodes: &[Episode]) -> Result<()> {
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
        Ok(())
    }

    /// The guide identifiers used by the channels.
    pub fn guides(&self) -> Result<HashSet<String>> {
        let mut stmt = self.db.prepare("SELECT DISTINCT guide FROM title WHERE guide IS NOT NULL")?;
        Ok(stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_guide(&mut self, source: &str, programmes: &[Programme]) -> Result<()> {
        let tx = self.db.transaction()?;
        let id: i64 = tx.query_row("SELECT id FROM source WHERE name = ?1", [source], |r| r.get(0))?;
        tx.execute("DELETE FROM programme WHERE source_id = ?1", [id])?;
        {
            let mut put = tx.prepare(
                "INSERT OR IGNORE INTO programme (source_id, guide, start, stop, data) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for p in programmes {
                put.execute(params![id, p.guide, p.start, p.stop, serde_json::to_string(p)?])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
