//! What the screens show.

use crate::entry::{Details, Episode, Kind, Programme};
use crate::identify;
use crate::people::{Resume, Watch};
use crate::read;
use crate::store::{Store, Title, Version, json, now};
use anyhow::Result;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use utoipa::ToSchema;

/// A title worth a large picture.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Featured {
    pub title: Title,
    pub details: Details,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Channel {
    pub title: Title,
    /// What it is about: "sport", "news"...
    pub topic: Option<String>,
    pub favourite: bool,
    pub now: Option<Programme>,
    pub next: Option<Programme>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Row {
    pub kind: Kind,
    /// Without a genre, the row shows the latest titles.
    pub genre: Option<String>,
    pub titles: Vec<Title>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Home {
    pub featured: Vec<Featured>,
    pub resume: Vec<Resume>,
    pub live: Vec<Channel>,
    pub favourites: Vec<Title>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Page {
    pub title: Title,
    /// Here the genres are ours, not the source's words.
    pub details: Details,
    pub versions: Vec<Version>,
    pub similar: Vec<Title>,
    pub favourite: bool,
    /// For a film, at most one.
    pub watched: Vec<Watch>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct EpisodeCard {
    pub season: u16,
    pub number: u16,
    pub name: Option<String>,
    pub plot: Option<String>,
    pub minutes: Option<u16>,
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Group {
    pub id: String,
    pub titles: usize,
}

const ROW: usize = 24;
const DAY: i64 = 86400;

/// A different but stable order every day.
fn shuffle<T>(items: &mut [T], day: i64, id: impl Fn(&T) -> &str) {
    items.sort_by_key(|i| {
        id(i).bytes().fold(day as u64 ^ 0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    });
}

impl Store {
    pub fn home(&self, profile: i64) -> Result<Home> {
        let day = now() / DAY;
        let recent = |kind| -> Result<Vec<Title>> {
            self.titles(
                "FROM title t WHERE NOT t.adult AND t.kind = ?1 AND t.image IS NOT NULL
                   AND t.year <= CAST(strftime('%Y', 'now') AS INTEGER)
                 ORDER BY t.year DESC, t.added DESC, t.key LIMIT ?2",
                params![Kind::as_str(kind), ROW],
            )
        };
        let mut rows = vec![
            Row { kind: Kind::Movie, genre: None, titles: recent(Kind::Movie)? },
            Row { kind: Kind::Series, genre: None, titles: recent(Kind::Series)? },
        ];
        for kind in [Kind::Movie, Kind::Series] {
            let mut genres = self.genres(kind)?;
            genres.retain(|g| g.titles >= 60);
            shuffle(&mut genres, day, |g| &g.id);
            for genre in genres.into_iter().take(3) {
                rows.push(Row { kind, titles: self.selection(kind, &genre.id, day)?, genre: Some(genre.id) });
            }
        }
        // Films and series alternate.
        rows[2..].sort_by_key(|r| r.genre.clone());
        Ok(Home {
            featured: self.featured(day)?,
            resume: self.resume(profile)?,
            live: self.live_now(profile)?,
            favourites: self.favourites(profile)?,
            rows,
        })
    }

    /// Well-known titles of a genre. Without metadata, a title with many
    /// versions is the closest thing.
    fn selection(&self, kind: Kind, genre: &str, day: i64) -> Result<Vec<Title>> {
        let mut titles = self.titles(
            "FROM title t JOIN title_genre g ON g.title = t.rowid
             WHERE g.genre = ?2 AND t.kind = ?1 AND NOT t.adult AND t.image IS NOT NULL
             ORDER BY t.votes DESC, t.versions DESC, t.year DESC, t.key LIMIT ?3",
            params![kind.as_str(), genre, ROW * 4],
        )?;
        shuffle(&mut titles, day, |t| &t.id);
        titles.truncate(ROW);
        Ok(titles)
    }

    fn featured(&self, day: i64) -> Result<Vec<Featured>> {
        let mut titles = self.titles(
            "FROM title t WHERE NOT t.adult AND t.kind <> 'live' AND t.image IS NOT NULL
               AND t.year BETWEEN CAST(strftime('%Y', 'now') AS INTEGER) - 2 AND CAST(strftime('%Y', 'now') AS INTEGER)
               AND t.details ->> 'backdrop' IS NOT NULL AND length(t.details ->> 'plot') > 60
             ORDER BY t.votes DESC, t.versions DESC, t.added DESC, t.key LIMIT 40",
            [],
        )?;
        shuffle(&mut titles, day, |t| &t.id);
        titles.truncate(6);
        titles.into_iter().map(|title| Ok(Featured { details: self.details(&title.id)?, title })).collect()
    }

    fn details(&self, title_id: &str) -> Result<Details> {
        let details: String = self.db.query_row("SELECT details FROM title WHERE id = ?1", [title_id], |r| r.get(0))?;
        let mut details: Details = json(&details)?;
        let mut stmt = self.db.prepare_cached(
            "SELECT g.genre FROM title_genre g JOIN title t ON t.rowid = g.title WHERE t.id = ?1 ORDER BY 1",
        )?;
        let main = std::mem::take(&mut details.genres);
        details.genres = stmt.query_map([title_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        // The metadata service puts the main genre first.
        details.genres.sort_by_key(|g| main.iter().position(|m| m == g).unwrap_or(usize::MAX));
        Ok(details)
    }

    pub fn title(&self, title_id: &str) -> Result<Option<Title>> {
        Ok(self.titles("FROM title t WHERE t.id = ?1", [title_id])?.pop())
    }

    pub fn page(&self, profile: i64, title_id: &str) -> Result<Option<Page>> {
        let Some(title) = self.title(title_id)? else { return Ok(None) };
        let similar = self.titles(
            "FROM title t JOIN title me ON me.id = ?1 JOIN title_genre g ON g.title = t.rowid
             WHERE t.kind = me.kind AND t.kind <> 'live' AND t.id <> me.id AND NOT t.adult AND t.image IS NOT NULL
               AND g.genre IN (SELECT genre FROM title_genre WHERE title = me.rowid)
             GROUP BY t.rowid
             ORDER BY count(*) DESC, abs(coalesce(t.year, 0) - coalesce(me.year, 0)), t.votes DESC, t.versions DESC, t.key LIMIT ?2",
            params![title_id, ROW],
        )?;
        Ok(Some(Page {
            details: self.details(title_id)?,
            versions: self.versions(title_id)?,
            similar,
            favourite: self.is_favourite(profile, title_id)?,
            watched: self.watched(profile, title_id)?,
            title,
        }))
    }

    /// The genres of films or series, largest first; or the topics of channels.
    pub fn genres(&self, kind: Kind) -> Result<Vec<Group>> {
        self.groups(
            "SELECT g.genre, count(*) FROM title_genre g JOIN title t ON t.rowid = g.title
             WHERE t.kind = ?1 AND NOT t.adult GROUP BY 1 ORDER BY 2 DESC, 1",
            kind,
        )
    }

    /// Every country we know, those with the most channels first.
    pub fn markets(&self) -> Result<Vec<Group>> {
        let mut markets = self.groups(
            "SELECT market, count(*) FROM title WHERE kind = ?1 AND market IS NOT NULL AND NOT adult
             GROUP BY 1 ORDER BY 2 DESC, 1",
            Kind::Live,
        )?;
        let empty = self.rules.markets().into_iter().filter(|m| markets.iter().all(|g| g.id != *m));
        let empty: Vec<Group> = empty.map(|m| Group { id: m.to_owned(), titles: 0 }).collect();
        markets.extend(empty);
        Ok(markets)
    }

    fn groups(&self, sql: &str, kind: Kind) -> Result<Vec<Group>> {
        let mut stmt = self.db.prepare_cached(sql)?;
        let groups = stmt.query_map([kind.as_str()], |r| Ok(Group { id: r.get(0)?, titles: r.get(1)? }))?;
        Ok(groups.collect::<rusqlite::Result<_>>()?)
    }

    /// What is on now and next. One guide is used, even if several have it.
    fn on_air(&self, guide: &str, at: i64) -> Result<(Option<Programme>, Option<Programme>)> {
        let mut programmes = self.programmes(guide, at, 2)?.into_iter();
        let first = programmes.next();
        Ok(match first {
            Some(p) if p.start <= at => (Some(p), programmes.next()),
            later => (None, later),
        })
    }

    fn programmes(&self, guide: &str, from: i64, limit: usize) -> Result<Vec<Programme>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT data FROM programme WHERE guide = ?1 AND stop > ?2
               AND source_id = (SELECT min(source_id) FROM programme WHERE guide = ?1)
             ORDER BY start LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![guide, from, limit], |r| r.get::<_, String>(0))?;
        rows.map(|r| json(&r?)).collect()
    }

    pub fn schedule(&self, title_id: &str) -> Result<Vec<Programme>> {
        match self.title(title_id)?.and_then(|t| t.guide) {
            Some(guide) => self.programmes(&guide, now() - 3 * 3600, 200),
            None => Ok(Vec::new()),
        }
    }

    fn channel(&self, profile: i64, title: Title) -> Result<Channel> {
        let (on, next) = match &title.guide {
            Some(guide) => self.on_air(guide, now())?,
            None => (None, None),
        };
        let mut topic = self
            .db
            .prepare_cached("SELECT g.genre FROM title_genre g JOIN title t ON t.rowid = g.title WHERE t.id = ?1")?;
        Ok(Channel {
            topic: topic.query_row([&title.id], |r| r.get(0)).optional()?,
            favourite: self.is_favourite(profile, &title.id)?,
            title,
            now: on,
            next,
        })
    }

    pub fn channels(&self, profile: i64, market: &str, event: bool) -> Result<Vec<Channel>> {
        let titles = self.titles(
            "FROM title t WHERE t.kind = 'live' AND t.event = ?2 AND (t.market = ?1 OR t.market IS NULL) AND NOT t.adult
             ORDER BY t.position",
            params![market, event],
        )?;
        titles.into_iter().map(|t| self.channel(profile, t)).collect()
    }

    /// Favourite channels, then general ones of the home country.
    fn live_now(&self, profile: i64) -> Result<Vec<Channel>> {
        let titles = self.titles(
            "FROM title t JOIN profile p ON p.id = ?1
             LEFT JOIN favourite f ON f.profile_id = p.id AND f.title_id = t.id
             WHERE t.kind = 'live' AND NOT t.adult AND NOT t.event
               AND (f.title_id IS NOT NULL OR (t.market = p.market AND EXISTS
                    (SELECT 1 FROM programme WHERE guide = t.guide AND start <= ?2 AND stop > ?2)))
             ORDER BY f.title_id IS NULL, f.added,
                 NOT EXISTS (SELECT 1 FROM title_genre WHERE title = t.rowid AND genre = 'general'),
                 t.position LIMIT 40",
            params![profile, now()],
        )?;
        let mut channels = titles.into_iter().map(|t| self.channel(profile, t)).collect::<Result<Vec<_>>>()?;
        // Sister channels often show the same thing.
        let mut seen = BTreeSet::new();
        channels.retain(|c| c.favourite || c.now.as_ref().is_none_or(|p| seen.insert((p.title.clone(), p.start))));
        channels.truncate(16);
        Ok(channels)
    }

    /// The episodes known so far, whichever version has them.
    pub fn episodes(&self, title_id: &str) -> Result<Vec<EpisodeCard>> {
        let mut merged: BTreeMap<(u16, u16), EpisodeCard> = BTreeMap::new();
        for (_, episode) in self.source_episodes(title_id)? {
            let card = merged.entry((episode.season, episode.number)).or_insert(EpisodeCard {
                season: episode.season,
                number: episode.number,
                name: None,
                plot: None,
                minutes: None,
                image: None,
            });
            card.name = card.name.take().or(episode.name.as_deref().and_then(read::episode_name));
            card.plot = card.plot.take().or(episode.plot);
            card.minutes = card.minutes.or(episode.minutes.filter(|m| *m > 0));
            card.image = card.image.take().or(episode.image);
        }
        if let Some((_, tmdb)) = identify::tmdb_of(title_id) {
            let seasons: BTreeSet<u16> = merged.keys().map(|(season, _)| *season).collect();
            for season in seasons {
                let known = self.known_season(tmdb, season)?;
                // Sources sometimes count episodes their own way. Names of
                // other episodes would be worse than none.
                let mut ours = merged.values().filter(|e| e.season == season);
                if !ours.all(|e| known.iter().any(|k| k.number == e.number)) {
                    continue;
                }
                for k in known {
                    if let Some(card) = merged.get_mut(&(season, k.number)) {
                        card.name = k.name.or(card.name.take());
                        card.plot = k.plot.or(card.plot.take());
                        card.minutes = k.minutes.or(card.minutes);
                        card.image = k.image.or(card.image.take());
                    }
                }
            }
        }
        Ok(merged.into_values().collect())
    }

    /// Every episode of every version, best version first.
    pub(crate) fn source_episodes(&self, title_id: &str) -> Result<Vec<(i64, Episode)>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT v.entry_id, a.episodes FROM version v JOIN answer a ON a.entry_id = v.entry_id
             WHERE v.title_id = ?1 ORDER BY v.rank",
        )?;
        let rows = stmt.query_map([title_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut all = Vec::new();
        for row in rows {
            let (entry_id, episodes) = row?;
            all.extend(json::<Vec<Episode>>(&episodes)?.into_iter().map(|e| (entry_id, e)));
        }
        Ok(all)
    }
}
