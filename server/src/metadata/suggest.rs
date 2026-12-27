//! What a person may like: what those who liked the same titles also liked, by
//! the metadata service, weighed by what this person watches. Nothing about them
//! leaves the server, except the numbers of the titles.

use crate::accounts::profiles::Watch;
use crate::catalogue::entry::Kind;
use crate::catalogue::identify::{Identity, tmdb_of};
use crate::metadata::tmdb::Client;
use crate::metadata::{Metadata, each};
use crate::store::{DAY, Store, Title, now};
use anyhow::Result;
use futures_util::FutureExt;
use rusqlite::{OptionalExtension, params};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const POPULAR_AGAIN: i64 = DAY;
const LIKE_AGAIN: i64 = 14 * DAY;
/// Older ones say little about what a person wants tonight.
const MOST_LIKED: usize = 40;

pub(crate) fn popular(kind: Kind) -> String {
    format!("popular {}", kind.as_str())
}

pub(crate) fn like(title_id: &str) -> String {
    format!("like {title_id}")
}

/// What someone watched and kept, and how much they seem to like it.
#[derive(Default)]
pub(crate) struct Taste {
    /// The strongest first, up to 1.
    liked: Vec<(String, f64)>,
    /// Not to be suggested: they know it already.
    known: BTreeSet<String>,
    /// The share of what they like that has each genre.
    genres: HashMap<String, f64>,
}

impl Taste {
    pub fn of_genre(&self, genre: &str) -> f64 {
        self.genres.get(genre).copied().unwrap_or(0.0)
    }
}

/// A bit less than half after this many days.
fn fresh(updated: i64, days: f64) -> f64 {
    0.5f64.powf((now() - updated).max(0) as f64 / DAY as f64 / days)
}

impl Metadata {
    /// Learns what is popular, and what is like the titles people here like.
    pub(crate) async fn learn_likes(&self, service: &Client) -> Result<()> {
        for kind in [Kind::Movie, Kind::Series] {
            if self.store().read().list_is_old(&popular(kind), POPULAR_AGAIN)? {
                let ids = service.popular(kind).await?;
                self.save_ids(popular(kind), kind, ids).await?;
            }
        }
        let wanted = self.store().read().unknown_likes()?;
        each(wanted, |title| async move { self.learn_like(service, &title).await }.boxed()).await?;
        Ok(())
    }

    /// The same for a title that someone just started or kept.
    pub async fn ask_what_is_like(&self, title_id: &str) {
        let Some(service) = self.service() else { return };
        let old = self.store().read().list_is_old(&like(title_id), LIKE_AGAIN).unwrap_or(false);
        if old && let Err(e) = self.learn_like(&service, title_id).await {
            eprintln!("what is like {title_id}: {e:#}");
        }
    }

    async fn learn_like(&self, service: &Client, title_id: &str) -> Result<()> {
        let Some((kind, id)) = tmdb_of(title_id) else { return Ok(()) };
        let ids = service.liked_with(kind, id).await?;
        self.save_ids(like(title_id), kind, ids).await
    }

    async fn save_ids(&self, name: String, kind: Kind, ids: Vec<u32>) -> Result<()> {
        let titles: Vec<String> = ids.into_iter().map(|id| Identity::Tmdb(kind, id).to_string()).collect();
        self.store().write(move |store| store.save_list(&name, &titles)).await
    }
}

impl Store {
    pub(crate) fn list_is_old(&self, name: &str, after: i64) -> Result<bool> {
        let mut stmt = self.db.prepare_cached("SELECT 1 FROM list WHERE name = ?1 AND fetched > ?2")?;
        Ok(!stmt.exists(params![name, now() - after])?)
    }

    pub fn save_list(&self, name: &str, titles: &[String]) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO list (name, fetched, data) VALUES (?1, ?2, ?3)",
            params![name, now(), serde_json::to_string(titles)?],
        )?;
        Ok(())
    }

    /// Titles that people here watched or kept, and nothing is known to be like.
    fn unknown_likes(&self) -> Result<Vec<String>> {
        let mut stmt = self.db.prepare(
            "SELECT title_id FROM (SELECT title_id, updated FROM watch UNION ALL SELECT title_id, added FROM favourite)
             WHERE title_id LIKE '%:tmdb:%'
               AND NOT EXISTS (SELECT 1 FROM list WHERE name = 'like ' || title_id AND fetched > ?1)
             GROUP BY title_id ORDER BY max(updated) DESC LIMIT 300",
        )?;
        let titles = stmt.query_map([now() - LIKE_AGAIN], |r| r.get(0))?;
        Ok(titles.collect::<rusqlite::Result<_>>()?)
    }

    /// The titles of a list that a person can watch, in its order.
    pub(crate) fn listed(&self, name: &str, limit: usize) -> Result<Vec<Title>> {
        self.titles(
            "FROM list l CROSS JOIN json_each(l.data) j CROSS JOIN title t ON t.id = j.value
             WHERE l.name = ?1 AND NOT t.adult AND t.image IS NOT NULL ORDER BY j.key LIMIT ?2",
            params![name, limit],
        )
    }

    pub(crate) fn taste(&self, profile: i64) -> Result<Taste> {
        let mut liked: BTreeMap<String, f64> = BTreeMap::new();
        let mut known = BTreeSet::new();
        let mut watched = self.db.prepare_cached(
            "SELECT title_id, season, number, position, duration, updated FROM watch WHERE profile_id = ?1 AND duration > 0",
        )?;
        let watched = watched.query_map([profile], |r| {
            let watch = Watch { season: r.get(1)?, number: r.get(2)?, position: r.get(3)?, duration: r.get(4)? };
            Ok((r.get::<_, String>(0)?, watch, r.get::<_, i64>(5)?))
        })?;
        for row in watched {
            let (title, watch, updated) = row?;
            let share = if watch.finished() { 1.0 } else { f64::from(watch.position) / f64::from(watch.duration) };
            // Three episodes say as much as a whole film.
            let weight = share * fresh(updated, 60.0) * if watch.number > 0 { 0.34 } else { 1.0 };
            *liked.entry(title.clone()).or_default() += weight;
            known.insert(title);
        }
        let mut kept = self.db.prepare_cached("SELECT title_id, added FROM favourite WHERE profile_id = ?1")?;
        for row in kept.query_map([profile], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
            let (title, added) = row?;
            *liked.entry(title.clone()).or_default() += 0.6 * fresh(added, 180.0);
            known.insert(title);
        }
        // Left after a few minutes: not to their taste.
        let mut liked: Vec<(String, f64)> = liked.into_iter().map(|(t, w)| (t, w.min(1.0))).collect();
        liked.retain(|(_, weight)| *weight > 0.05);
        liked.sort_by(|a, b| b.1.total_cmp(&a.1));
        liked.truncate(MOST_LIKED);

        let mut genres: HashMap<String, f64> = HashMap::new();
        let all: f64 = liked.iter().map(|(_, weight)| weight).sum();
        for (title, weight) in &liked {
            for genre in self.genres_of(title)? {
                *genres.entry(genre).or_default() += weight / all;
            }
        }
        Ok(Taste { liked, known, genres })
    }

    fn genres_of(&self, title_id: &str) -> Result<Vec<String>> {
        let mut stmt = self
            .db
            .prepare_cached("SELECT g.genre FROM title t JOIN title_genre g ON g.title = t.rowid WHERE t.id = ?1")?;
        Ok(stmt.query_map([title_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// From 0, for what nobody saw, to 1.
    fn fame(&self, title_id: &str) -> Result<f64> {
        let mut stmt = self.db.prepare_cached("SELECT votes FROM title WHERE id = ?1")?;
        let votes: u32 = stmt.query_row([title_id], |r| r.get(0))?;
        Ok((f64::from(votes + 1).log10() / 4.5).min(1.0).powi(2))
    }

    /// What this person may like most.
    pub(crate) fn for_you(&self, taste: &Taste, limit: usize) -> Result<Vec<Title>> {
        let mut found: BTreeMap<String, (f64, Title)> = BTreeMap::new();
        for (seed, weight) in &taste.liked {
            for (rank, title) in self.listed(&like(seed), 60)?.into_iter().enumerate() {
                if !taste.known.contains(&title.id) {
                    let score = weight * (1.0 - rank as f64 / 80.0);
                    found.entry(title.id.clone()).or_insert((0.0, title)).0 += score;
                }
            }
        }
        let mut found: Vec<(f64, Title)> = found.into_values().collect();
        for (score, title) in &mut found {
            let genres = self.genres_of(&title.id)?;
            let close: f64 = genres.iter().map(|g| taste.of_genre(g)).sum::<f64>() / genres.len().max(1) as f64;
            *score *= (0.5 + close) * (0.3 + 0.7 * self.fame(&title.id)?);
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(found.into_iter().take(limit).map(|(_, title)| title).collect())
    }

    /// The titles this person liked most lately, each with others like it. What
    /// is `shown` already is left out.
    pub(crate) fn because(
        &self,
        profile: i64,
        taste: &Taste,
        shown: &[Title],
        limit: usize,
    ) -> Result<Vec<(String, Vec<Title>)>> {
        const ENOUGH: usize = 6;
        let mut shown: BTreeSet<String> = shown.iter().map(|t| t.id.clone()).collect();
        let mut last = self.db.prepare_cached(
            "SELECT max(updated) FROM watch WHERE profile_id = ?1 AND title_id = ?2 AND duration > 0",
        )?;
        let mut seeds = Vec::new();
        for (seed, _) in taste.liked.iter().filter(|(_, weight)| *weight >= 0.3) {
            let updated: Option<i64> = last.query_row(params![profile, seed], |r| r.get(0)).optional()?.flatten();
            seeds.extend(updated.map(|u| (u, seed)));
        }
        seeds.sort_by(|a, b| b.cmp(a));
        let mut rows = Vec::new();
        for (_, seed) in seeds {
            let Some(because) = self.title(seed)? else { continue };
            let mut titles = self.listed(&like(seed), 60)?;
            titles.retain(|t| !taste.known.contains(&t.id) && !shown.contains(&t.id));
            if titles.len() >= ENOUGH {
                shown.extend(titles.iter().map(|t| t.id.clone()));
                rows.push((because.name, titles));
            }
            if rows.len() == limit {
                break;
            }
        }
        Ok(rows)
    }
}
