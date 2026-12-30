//! What the screens show.

use crate::accounts::profiles::{Resume, Watch};
use crate::catalogue::entry::{Details, Episode, Kind, Programme};
use crate::catalogue::identify;
use crate::catalogue::parse;
use crate::catalogue::text;
use crate::metadata::platforms::Platform;
use crate::metadata::suggest;
use crate::store::{DAY, Store, Title, Version, json, now};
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
    /// How many days back its programmes can be watched.
    pub replay_days: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Schedule {
    pub programmes: Vec<Programme>,
    /// How many days back they can be watched.
    pub replay_days: i64,
}

/// A programme found by its name, and the channel that shows it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Showing {
    pub channel: Title,
    /// How many days back this channel can be watched.
    pub replay_days: i64,
    pub programme: Programme,
}

#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Row {
    pub theme: Theme,
    /// Both if there is none.
    pub kind: Option<Kind>,
    pub titles: Vec<Title>,
}

/// What the titles of a row have in common.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(tag = "id", rename_all = "kebab-case")]
pub enum Theme {
    /// Chosen for this person.
    ForYou,
    /// Like something they watched.
    Because {
        name: String,
    },
    /// What people look at this week.
    Popular,
    New,
    Genre {
        genre: String,
    },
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
    /// Where it can be seen in this person's country, besides here.
    pub platforms: Vec<Platform>,
    pub favourite: bool,
    /// For a film, at most one.
    pub watched: Vec<Watch>,
    /// Whether the sources said everything they know. Otherwise, ask again soon.
    pub complete: bool,
}

/// The episodes of a series.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Episodes {
    pub episodes: Vec<EpisodeCard>,
    /// See `Page::complete`.
    pub complete: bool,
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
                "FROM title t WHERE NOT t.adult AND t.kind = ?1 AND t.event = 0 AND t.image IS NOT NULL
                   AND t.year <= CAST(strftime('%Y', 'now') AS INTEGER)
                 ORDER BY t.year DESC, t.added DESC, t.key LIMIT ?2",
                params![Kind::as_str(kind), ROW],
            )
        };
        let taste = self.taste(profile)?;
        let for_you = self.for_you(&taste, ROW)?;
        let because = self.because(profile, &taste, &for_you, 2)?;
        let popular = [Kind::Movie, Kind::Series].map(|kind| self.listed(&suggest::popular(kind), ROW));
        let [films, series] = popular;
        let (films, series) = (films?, series?);
        let featured = self.featured(day, &[&for_you, &films, &series])?;

        // Fewer would only say that little is known about this person.
        let mut rows = Vec::new();
        if for_you.len() >= ROW / 3 {
            rows.push(Row { theme: Theme::ForYou, kind: None, titles: for_you });
        }
        rows.push(Row { theme: Theme::Popular, kind: Some(Kind::Movie), titles: films });
        rows.push(Row { theme: Theme::Popular, kind: Some(Kind::Series), titles: series });
        for (name, titles) in because {
            rows.push(Row { theme: Theme::Because { name }, kind: None, titles });
        }
        let mut chosen = Vec::new();
        for kind in [Kind::Movie, Kind::Series] {
            let mut genres = self.genres(kind)?;
            genres.retain(|g| g.titles >= 60);
            shuffle(&mut genres, day, |g| &g.id);
            // Those they like first.
            genres.sort_by(|a, b| taste.of_genre(&b.id).total_cmp(&taste.of_genre(&a.id)));
            chosen.extend(genres.into_iter().take(3).enumerate().map(|(place, g)| (place, kind, g.id)));
        }
        // Films and series alternate.
        chosen.sort_by_key(|(place, ..)| *place);
        for (_, kind, genre) in chosen {
            let titles = self.selection(kind, &genre, day)?;
            rows.push(Row { theme: Theme::Genre { genre }, kind: Some(kind), titles });
        }
        for kind in [Kind::Movie, Kind::Series] {
            rows.push(Row { theme: Theme::New, kind: Some(kind), titles: recent(kind)? });
        }
        rows.retain(|r| !r.titles.is_empty());
        Ok(Home {
            featured,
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
            // CROSS: a genre has fewer titles than a kind, which SQLite cannot know.
            "FROM title_genre g CROSS JOIN title t ON t.rowid = g.title
             WHERE g.genre = ?2 AND t.kind = ?1 AND NOT t.adult AND t.image IS NOT NULL
             ORDER BY t.votes DESC, t.versions DESC, t.year DESC, t.key LIMIT ?3",
            params![kind.as_str(), genre, ROW * 4],
        )?;
        shuffle(&mut titles, day, |t| &t.id);
        titles.truncate(ROW);
        Ok(titles)
    }

    /// Some of what is popular or suggested. Without that, recent titles that
    /// many people know.
    fn featured(&self, day: i64, worthy: &[&[Title]]) -> Result<Vec<Featured>> {
        const SHOWN: usize = 6;
        let mut featured: Vec<Featured> = Vec::new();
        for titles in worthy {
            let mut titles = titles.iter().take(12).collect::<Vec<_>>();
            shuffle(&mut titles, day, |t| &t.id);
            let mut left = SHOWN / worthy.len();
            for title in titles {
                let details = self.details(&title.id)?;
                let told = details.plot.as_ref().is_some_and(|p| p.len() > 60);
                if left > 0 && told && details.backdrop.is_some() && featured.iter().all(|f| f.title.id != title.id) {
                    featured.push(Featured { title: title.clone(), details });
                    left -= 1;
                }
            }
        }
        if featured.len() >= SHOWN / 2 {
            shuffle(&mut featured, day, |f| &f.title.id);
            return Ok(featured);
        }
        let mut titles = self.titles(
            "FROM title t WHERE NOT t.adult AND t.kind <> 'live' AND t.image IS NOT NULL
               AND t.year BETWEEN CAST(strftime('%Y', 'now') AS INTEGER) - 2 AND CAST(strftime('%Y', 'now') AS INTEGER)
               AND t.details ->> 'backdrop' IS NOT NULL AND length(t.details ->> 'plot') > 60
             ORDER BY t.votes DESC, t.versions DESC, t.added DESC, t.key LIMIT 40",
            [],
        )?;
        shuffle(&mut titles, day, |t| &t.id);
        titles.truncate(SHOWN);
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
        Ok(Some(Page {
            details: self.details(title_id)?,
            versions: self.versions(title_id)?,
            platforms: self.platforms_of(profile, title_id)?,
            favourite: self.is_favourite(profile, title_id)?,
            watched: self.watched(profile, title_id)?,
            title,
            complete: true,
        }))
    }

    /// Films or series like this one: first what those who liked it also liked,
    /// then the best known with the same people, then those of the same genres and
    /// years.
    pub fn similar(&self, title_id: &str) -> Result<Vec<Title>> {
        if self.title(title_id)?.is_none() {
            return Ok(Vec::new());
        }
        let mut similar = self.listed(&suggest::like(title_id), ROW)?;
        // The rest is slower to find, and less good.
        if similar.len() >= ROW / 2 {
            return Ok(similar);
        }
        let details = self.details(title_id)?;
        let people = details.people().map(|p| format!("\"{}\"", text::key(p))).collect::<Vec<_>>().join(" OR ");
        let mut same_people = Vec::new();
        if !people.is_empty() {
            same_people = self.titles(
                "FROM title t WHERE t.rowid IN
                     (SELECT o.rowid FROM title_search s JOIN title o ON o.rowid = s.rowid JOIN title me ON me.id = ?1
                      WHERE title_search MATCH 'people : (' || ?2 || ')' AND o.kind = me.kind AND o.id <> me.id
                          AND NOT o.adult AND o.image IS NOT NULL
                      ORDER BY s.rank LIMIT 20)
                 ORDER BY t.votes DESC, t.key LIMIT ?3",
                params![title_id, people, ROW / 3],
            )?;
        }
        let same_genres = self.titles(
            "FROM title t JOIN title me ON me.id = ?1 JOIN title_genre g ON g.title = t.rowid
             WHERE t.kind = me.kind AND t.kind <> 'live' AND t.id <> me.id AND NOT t.adult AND t.image IS NOT NULL
               AND g.genre IN (SELECT genre FROM title_genre WHERE title = me.rowid)
             GROUP BY t.rowid
             ORDER BY count(*) DESC, abs(coalesce(t.year, 0) - coalesce(me.year, 0)) / 8, t.votes DESC, t.versions DESC, t.key
             LIMIT ?2",
            params![title_id, ROW],
        )?;
        for title in same_people.into_iter().chain(same_genres) {
            if similar.iter().all(|s| s.id != title.id) {
                similar.push(title);
            }
        }
        similar.truncate(ROW);
        Ok(similar)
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

    pub(crate) fn programmes(&self, guide: &str, from: i64, limit: usize) -> Result<Vec<Programme>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT data FROM programme WHERE guide = ?1 AND stop > ?2
               AND source_id = (SELECT min(source_id) FROM programme WHERE guide = ?1)
             ORDER BY start LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![guide, from, limit], |r| r.get::<_, String>(0))?;
        rows.map(|r| json(&r?)).collect()
    }

    /// How many days back the programmes of a channel can be watched.
    pub(crate) fn replay_days(&self, title_id: &str) -> Result<i64> {
        let mut stmt = self
            .db
            .prepare_cached("SELECT coalesce(max(data ->> 'catchup_days'), 0) FROM version WHERE title_id = ?1")?;
        Ok(stmt.query_row([title_id], |r| r.get(0))?)
    }

    pub fn schedule(&self, title_id: &str) -> Result<Schedule> {
        let replay_days = self.replay_days(title_id)?;
        let since = now() - (replay_days * DAY).max(3 * 3600);
        let programmes = match self.title(title_id)?.and_then(|t| t.guide) {
            Some(guide) => self.programmes(&guide, since, 3000)?,
            None => Vec::new(),
        };
        Ok(Schedule { programmes, replay_days })
    }

    /// The guide of a channel and the first of its days that can be watched
    /// again, if its programmes are not known that far back. With the source whose
    /// programmes are shown.
    pub fn unknown_past(&self, title_id: &str) -> Result<Option<(String, i64)>> {
        let days = self.replay_days(title_id)?;
        let Some(guide) = self.title(title_id)?.and_then(|t| t.guide).filter(|_| days > 0) else { return Ok(None) };
        let (oldest, source): (Option<i64>, Option<i64>) = self.db.query_row(
            "SELECT min(start), source_id FROM programme WHERE guide = ?1
               AND source_id = (SELECT min(source_id) FROM programme WHERE guide = ?1)",
            [&guide],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(source.filter(|_| oldest.is_some_and(|o| o > now() - days * DAY + DAY / 2)).map(|source| (guide, source)))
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
            replay_days: self.replay_days(&title.id)?,
            title,
            now: on,
            next,
        })
    }

    /// Those whose programmes are known come first: the others are rarely what
    /// people look for.
    pub fn channels(&self, profile: i64, market: &str, event: bool) -> Result<Vec<Channel>> {
        let titles = self.titles(
            "FROM title t WHERE t.kind = 'live' AND t.event = ?2 AND (t.market = ?1 OR t.market IS NULL) AND NOT t.adult
             ORDER BY NOT t.event AND NOT EXISTS (SELECT 1 FROM programme p WHERE p.guide = t.guide), t.position",
            params![market, event],
        )?;
        titles.into_iter().map(|t| self.channel(profile, t)).collect()
    }

    /// What is worth an evening on each channel, by its title: two programmes at
    /// most, without the short ones between them. The evening starts at `from`.
    pub fn evening(&self, market: &str, from: i64) -> Result<BTreeMap<String, Vec<Programme>>> {
        const LONG: i64 = 25 * 60;
        let mut stmt = self.db.prepare_cached(
            "SELECT id, guide FROM title WHERE kind = 'live' AND NOT event AND NOT adult AND guide IS NOT NULL
               AND (market = ?1 OR market IS NULL)",
        )?;
        let channels = stmt.query_map([market], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut evening = BTreeMap::new();
        for channel in channels {
            let (id, guide) = channel?;
            // What is nearly over then belongs to the afternoon.
            let mut programmes = self.programmes(&guide, from + LONG, 20)?;
            programmes.retain(|p| p.stop - p.start >= LONG && p.start < from + 6 * 3600);
            programmes.truncate(2);
            if !programmes.is_empty() {
                evening.insert(id, programmes);
            }
        }
        Ok(evening)
    }

    /// What the channels of this person show, by name: on now, then coming, then
    /// what can still be watched. Many channels repeat the same thing: the
    /// nearest is enough.
    pub fn search_programmes(&self, profile: i64, words: &str) -> Result<Vec<Showing>> {
        const SHOWN: usize = 20;
        let query = text::query(&text::key(words));
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self.db.prepare_cached(
            "WITH found AS (
                 SELECT p.start, p.stop, p.data, t.id, t.position, f.title_id IS NOT NULL AS favourite,
                     (SELECT coalesce(max(data ->> 'catchup_days'), 0) FROM version WHERE title_id = t.id) AS days
                 FROM programme_search s JOIN programme p ON p.id = s.rowid
                     JOIN title t ON t.guide = p.guide AND NOT t.event AND NOT t.adult
                     JOIN profile me ON me.id = ?1
                     LEFT JOIN favourite f ON f.profile_id = me.id AND f.title_id = t.id
                 WHERE programme_search MATCH ?2 AND (t.market = me.market OR f.title_id IS NOT NULL)
                     AND p.source_id = (SELECT min(source_id) FROM programme WHERE guide = p.guide))
             SELECT id, days, data FROM found WHERE stop > ?3 OR start > ?3 - days * ?4
             ORDER BY CASE WHEN stop <= ?3 THEN 2 WHEN start > ?3 THEN 1 ELSE 0 END,
                 abs(start - ?3), NOT favourite, position",
        )?;
        let now = now();
        let mut rows = stmt.query(params![profile, query, now, DAY])?;
        let mut seen = BTreeSet::new();
        let mut showings = Vec::new();
        while let Some(r) = rows.next()?.filter(|_| showings.len() < SHOWN) {
            let programme: Programme = json(&r.get::<_, String>(2)?)?;
            if seen.insert((text::key(&programme.title), programme.stop <= now))
                && let Some(channel) = self.title(&r.get::<_, String>(0)?)?
            {
                showings.push(Showing { channel, replay_days: r.get(1)?, programme });
            }
        }
        Ok(showings)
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

    /// The episodes known so far, whichever version has them. Before any source
    /// answered, those there should be can be `expected`.
    pub fn episodes(&self, title_id: &str, expected: bool) -> Result<Vec<EpisodeCard>> {
        let mut merged: BTreeMap<(u16, u16), EpisodeCard> = BTreeMap::new();
        if expected
            && !self.is_answered(title_id)?
            && let Some((_, tmdb)) = identify::tmdb_of(title_id)
        {
            let known = self.known_episodes(tmdb)?.into_iter().map(|(season, e)| EpisodeCard {
                season,
                number: e.number,
                name: e.name,
                plot: e.plot,
                minutes: e.minutes,
                image: e.image,
            });
            let mut known: Vec<EpisodeCard> = known.collect();
            known.sort_by_key(|e| (e.season, e.number));
            return Ok(known);
        }
        for (_, episode) in self.source_episodes(title_id)? {
            let card = merged.entry((episode.season, episode.number)).or_insert(EpisodeCard {
                season: episode.season,
                number: episode.number,
                name: None,
                plot: None,
                minutes: None,
                image: None,
            });
            card.name = card.name.take().or(episode.name.as_deref().and_then(parse::episode_name));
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
