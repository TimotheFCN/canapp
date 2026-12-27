//! Profiles, and what each of them watches and keeps.

use crate::entry::{Kind, Programme};
use crate::store::{DAY, Store, Title, Viewer, now};
use anyhow::Result;
use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NewProfile {
    pub name: String,
    /// Index in the apps' palette.
    pub colour: u8,
    /// Language of the interface and of the sound, such as "fr".
    pub language: String,
    /// Country whose channels come first.
    pub market: String,
    /// Prefers the original sound with subtitles.
    #[serde(default)]
    pub original: bool,
    /// Only sees what is for children.
    #[serde(default)]
    pub child: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Profile {
    pub id: i64,
    #[serde(flatten)]
    pub profile: NewProfile,
    /// Others cannot enter it.
    pub pin: bool,
    /// The PIN must be given on this device.
    pub locked: bool,
}

/// How far a profile got. Films and channels are season 0, number 0.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Watch {
    pub season: u16,
    pub number: u16,
    /// Seconds since the beginning; on a channel, the Unix time of the moment.
    pub position: u32,
    /// Nothing on a channel, which has no end.
    pub duration: u32,
}

impl Watch {
    /// The end credits count as watched.
    pub fn finished(&self) -> bool {
        self.duration > 0 && self.position as f64 >= self.duration as f64 * 0.93
    }
}

/// Something to continue. `position` is 0 for the next episode of a series.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Resume {
    pub title: Title,
    pub watch: Watch,
    /// On a channel, what it showed at that moment.
    pub programme: Option<Programme>,
}

fn watch(r: &Row) -> rusqlite::Result<Watch> {
    Ok(Watch {
        season: r.get("season")?,
        number: r.get("number")?,
        position: r.get("position")?,
        duration: r.get("duration")?,
    })
}

fn profile(r: &Row) -> rusqlite::Result<Profile> {
    let profile = NewProfile {
        name: r.get("name")?,
        colour: r.get("colour")?,
        language: r.get("language")?,
        market: r.get("market")?,
        original: r.get("original")?,
        child: r.get("child")?,
    };
    let pin = r.get::<_, Option<String>>("pin")?.is_some();
    Ok(Profile { id: r.get("id")?, profile, pin, locked: pin })
}

impl Store {
    /// Those of an account.
    pub fn profiles(&self, account: i64) -> Result<Vec<Profile>> {
        let mut stmt = self.db.prepare_cached("SELECT * FROM profile WHERE account_id = ?1 ORDER BY id")?;
        let profiles = stmt.query_map([account], profile)?;
        Ok(profiles.collect::<rusqlite::Result<_>>()?)
    }

    pub fn profile(&self, id: i64) -> Result<Option<Profile>> {
        let mut stmt = self.db.prepare_cached("SELECT * FROM profile WHERE id = ?1")?;
        Ok(stmt.query_row([id], profile).optional()?)
    }

    /// This person, if the account has them, and whether they have a PIN.
    pub fn viewer(&self, account: i64, profile: i64) -> Result<Option<(Viewer, bool)>> {
        let sql = "SELECT child, pin IS NOT NULL FROM profile WHERE id = ?1 AND account_id = ?2";
        let mut stmt = self.db.prepare_cached(sql)?;
        Ok(stmt.query_row([profile, account], |r| Ok((Viewer { account, child: r.get(0)? }, r.get(1)?))).optional()?)
    }

    /// Whether the account keeps some of its people away from something: then not
    /// everyone may change its profiles.
    pub fn is_guarded(&self, account: i64) -> Result<bool> {
        let sql = "SELECT 1 FROM profile WHERE account_id = ?1 AND (child OR pin IS NOT NULL)";
        Ok(self.db.prepare_cached(sql)?.exists([account])?)
    }

    /// Nothing if the account is for one person and has its profile.
    pub fn add_profile(&self, account: i64, p: &NewProfile) -> Result<Option<Profile>> {
        let mut stmt = self.db.prepare_cached(
            "INSERT INTO profile (account_id, name, colour, language, market, original, child)
             SELECT id, ?2, ?3, ?4, ?5, ?6, ?7 FROM account a
             WHERE id = ?1 AND (kind = 'shared' OR NOT EXISTS (SELECT 1 FROM profile WHERE account_id = a.id))
             RETURNING *",
        )?;
        let values = params![account, p.name.trim(), p.colour, p.language, p.market, p.original, p.child];
        Ok(stmt.query_row(values, profile).optional()?)
    }

    /// Nothing if the account has no such profile.
    pub fn change_profile(&self, account: i64, id: i64, p: &NewProfile) -> Result<Option<Profile>> {
        let mut stmt = self.db.prepare_cached(
            "UPDATE profile SET name = ?3, colour = ?4, language = ?5, market = ?6, original = ?7, child = ?8
             WHERE account_id = ?1 AND id = ?2 RETURNING *",
        )?;
        let values = params![account, id, p.name.trim(), p.colour, p.language, p.market, p.original, p.child];
        Ok(stmt.query_row(values, profile).optional()?)
    }

    /// False if the shared account has no such profile. The only person of an
    /// account cannot be removed from it.
    pub fn remove_profile(&self, account: i64, id: i64) -> Result<bool> {
        let removed = self.db.execute(
            "DELETE FROM profile WHERE account_id = ?1 AND id = ?2
             AND EXISTS (SELECT 1 FROM account WHERE id = ?1 AND kind = 'shared')",
            [account, id],
        )?;
        Ok(removed > 0)
    }

    pub fn save_watch(&self, profile: i64, title: &str, version: i64, w: Watch) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO watch (profile_id, title_id, season, number, entry_id, position, duration, updated)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![profile, title, w.season, w.number, version, w.position, w.duration, now()],
        )?;
        Ok(())
    }

    pub fn forget_watch(&self, profile: i64, title: &str) -> Result<()> {
        self.db.execute("DELETE FROM watch WHERE profile_id = ?1 AND title_id = ?2", params![profile, title])?;
        Ok(())
    }

    pub fn watched(&self, profile: i64, title: &str) -> Result<Vec<Watch>> {
        let mut stmt = self
            .db
            .prepare_cached("SELECT * FROM watch WHERE profile_id = ?1 AND title_id = ?2 ORDER BY season, number")?;
        let watched = stmt.query_map(params![profile, title], watch)?;
        Ok(watched.collect::<rusqlite::Result<_>>()?)
    }

    pub fn resume(&self, profile: i64) -> Result<Vec<Resume>> {
        // The last thing watched of each title.
        let mut stmt = self.db.prepare_cached(
            "SELECT title_id, season, number, position, duration, max(updated) FROM watch
             WHERE profile_id = ?1 GROUP BY title_id ORDER BY 6 DESC LIMIT 40",
        )?;
        let last = stmt.query_map([profile], |r| Ok((r.get::<_, String>(0)?, watch(r)?)))?;
        let mut resume = Vec::new();
        for row in last {
            let (id, last) = row?;
            let Some(title) = self.title(&id)? else { continue };
            if title.kind == Kind::Live {
                let programme = self.shown_at(&title, last.position.into())?;
                resume.extend(programme.map(|p| Resume { title, watch: last, programme: Some(p) }));
                continue;
            }
            let watch = if !last.finished() {
                Some(last)
            } else if last.season == 0 && last.number == 0 {
                None
            } else {
                let next = self.episodes(&id)?.into_iter().find(|e| (e.season, e.number) > (last.season, last.number));
                next.map(|e| Watch { season: e.season, number: e.number, position: 0, duration: 0 })
            };
            resume.extend(watch.map(|watch| Resume { title, watch, programme: None }));
        }
        resume.truncate(20);
        Ok(resume)
    }

    /// What a channel showed at a moment, if the rest can still be watched.
    fn shown_at(&self, channel: &Title, moment: i64) -> Result<Option<Programme>> {
        let kept = moment > now() - self.replay_days(&channel.id)? * DAY;
        let Some(guide) = channel.guide.as_deref().filter(|_| kept) else { return Ok(None) };
        let shown = self.programmes(guide, moment, 1)?.pop().filter(|p| p.start <= moment);
        let seconds = |s: i64| u32::try_from(s).unwrap_or(0);
        Ok(shown.filter(|p| {
            let (position, duration) = (seconds(moment - p.start), seconds(p.stop - p.start));
            !Watch { season: 0, number: 0, position, duration }.finished()
        }))
    }

    pub fn is_favourite(&self, profile: i64, title: &str) -> Result<bool> {
        let mut stmt = self.db.prepare_cached("SELECT 1 FROM favourite WHERE profile_id = ?1 AND title_id = ?2")?;
        Ok(stmt.exists(params![profile, title])?)
    }

    pub fn set_favourite(&self, profile: i64, title: &str, keep: bool) -> Result<()> {
        if keep {
            let entry: Option<i64> = self
                .db
                .query_row("SELECT entry_id FROM version WHERE title_id = ?1 ORDER BY rank LIMIT 1", [title], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(entry) = entry {
                self.db.execute(
                    "INSERT OR IGNORE INTO favourite (profile_id, title_id, entry_id, added) VALUES (?1, ?2, ?3, ?4)",
                    params![profile, title, entry, now()],
                )?;
            }
        } else {
            self.db
                .execute("DELETE FROM favourite WHERE profile_id = ?1 AND title_id = ?2", params![profile, title])?;
        }
        Ok(())
    }

    /// Films and series kept for later. Favourite channels are with the live ones.
    pub fn favourites(&self, profile: i64) -> Result<Vec<Title>> {
        self.titles(
            "FROM title t JOIN favourite f ON f.title_id = t.id
             WHERE f.profile_id = ?1 AND t.kind <> 'live' ORDER BY f.added DESC",
            [profile],
        )
    }
}
