//! Asking The Movie Database about films and series, with the token of the
//! person who runs the server.

use crate::catalogue::entry::{Details, Kind};
use crate::catalogue::identify::Known;
use crate::catalogue::{parse, text};
use anyhow::{Context, Result, bail};
use reqwest::StatusCode;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::Instant;

pub const ADDRESS: &str = "https://api.themoviedb.org/3";
const PICTURES: &str = "https://image.tmdb.org/t/p/w500";
/// More than this in one answer is refused.
const SEASONS_AT_ONCE: usize = 20;

/// Their genres in our words. Ours that are missing here ("sport", "show") are
/// only known from the sources.
const GENRES: [(u32, &[&str]); 26] = [
    (28, &["action"]),
    (12, &["adventure"]),
    (16, &["animation"]),
    (35, &["comedy"]),
    (80, &["crime"]),
    (99, &["documentary"]),
    (18, &["drama"]),
    (10751, &["family"]),
    (14, &["fantasy"]),
    (36, &["history"]),
    (27, &["horror"]),
    (10402, &["music"]),
    (9648, &["mystery"]),
    (10749, &["romance"]),
    (878, &["scifi"]),
    (53, &["thriller"]),
    (10752, &["war"]),
    (37, &["western"]),
    // Only for series.
    (10759, &["action", "adventure"]),
    (10762, &["family"]),
    (10764, &["reality"]),
    (10765, &["scifi", "fantasy"]),
    (10766, &["romance"]),
    (10767, &["reality"]),
    (10768, &["war"]),
    // Television films and news are not genres for us.
    (10770, &[]),
];

/// Countries whose ratings we read, with the language they speak.
const RATED: [(&str, &str); 9] = [
    ("FR", "fr"),
    ("US", "en"),
    ("GB", "en"),
    ("DE", "de"),
    ("ES", "es"),
    ("IT", "it"),
    ("NL", "nl"),
    ("PT", "pt"),
    ("BR", "pt"),
];

/// The age a rating stands for: "12A", "TV-14" and "M/12" say it, others are words.
fn age(rating: &str) -> Option<u8> {
    let digits: String = rating.chars().filter(char::is_ascii_digit).collect();
    match rating {
        "TP" | "U" | "G" | "T" | "L" | "AL" | "TV-Y" | "TV-G" => Some(0),
        "PG" | "TV-PG" => Some(8),
        "R" | "TV-MA" => Some(17),
        _ => digits.parse().ok().filter(|a| *a <= 18),
    }
}

pub fn has_genre(ours: &str) -> bool {
    GENRES.iter().any(|(_, words)| words.contains(&ours))
}

/// What there is to show about a title, beyond its names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    /// In the server's language, with our genres, the main one first.
    pub details: Details,
    /// For when nobody describes it in the server's language.
    pub english_plot: Option<String>,
    pub image: Option<String>,
    pub adult: bool,
    /// Made for families, and rated for children wherever it is rated. Ratings
    /// alone say what is harmless: many quiet dramas are for everyone.
    pub for_children: bool,
    /// How many people rated it: the well-known titles have many.
    pub votes: u32,
    /// The language it was made in, or a code that is none. Nothing in what was
    /// kept before anyone needed it.
    pub original: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub number: u16,
    pub name: Option<String>,
    pub plot: Option<String>,
    pub minutes: Option<u16>,
    pub image: Option<String>,
    /// The day it was first shown: "2026-12-24".
    #[serde(default)]
    pub aired: Option<String>,
}

/// The service does not accept the token.
#[derive(Debug)]
pub struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the metadata service refused the token")
    }
}

impl std::error::Error for Refused {}

pub struct Client {
    http: reqwest::Client,
    address: String,
    token: String,
    pub language: String,
    /// Asked to slow down: nothing is sent before.
    silent_until: Mutex<Instant>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(alias = "name")]
    title: String,
    #[serde(alias = "original_name")]
    original_title: String,
    #[serde(default)]
    original_language: String,
    overview: Option<String>,
    #[serde(alias = "first_air_date")]
    release_date: Option<String>,
    runtime: Option<u16>,
    #[serde(default)]
    genres: Vec<Genre>,
    #[serde(default)]
    adult: bool,
    #[serde(default)]
    vote_count: u32,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    #[serde(default)]
    credits: Credits,
    #[serde(default)]
    alternative_titles: Alternatives,
    #[serde(default)]
    translations: Translations,
    /// Films and series do not have the same form.
    #[serde(default, alias = "content_ratings")]
    release_dates: Ratings,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Ratings {
    results: Vec<Rating>,
}

#[derive(Deserialize)]
struct Rating {
    iso_3166_1: String,
    #[serde(default)]
    rating: String,
    /// One film has several: cinema, disc...
    #[serde(default)]
    release_dates: Vec<Release>,
}

#[derive(Deserialize)]
struct Release {
    #[serde(default)]
    certification: String,
}

impl Ratings {
    /// The strictest of some countries.
    fn strictest(&self, counts: impl Fn(&str) -> bool) -> Option<u8> {
        let there = self
            .results
            .iter()
            .filter(|r| RATED.iter().any(|(country, language)| *country == r.iso_3166_1 && counts(language)));
        there
            .flat_map(|r| r.release_dates.iter().map(|d| &d.certification).chain([&r.rating]))
            .filter_map(|r| age(r))
            .max()
    }
}

#[derive(Deserialize)]
struct Genre {
    id: u32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Credits {
    cast: Vec<Person>,
    crew: Vec<Person>,
}

#[derive(Deserialize)]
struct Person {
    name: String,
    #[serde(default)]
    job: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Alternatives {
    #[serde(alias = "results")]
    titles: Vec<Alternative>,
}

#[derive(Deserialize)]
struct Alternative {
    title: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Translations {
    translations: Vec<Translation>,
}

#[derive(Deserialize)]
struct Translation {
    iso_639_1: String,
    data: Translated,
}

/// Empty when it is the same as the original.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Translated {
    #[serde(alias = "name")]
    title: Option<String>,
    overview: Option<String>,
}

#[derive(Deserialize)]
struct Found {
    results: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    id: u32,
    #[serde(alias = "first_air_date")]
    release_date: Option<String>,
    #[serde(default)]
    popularity: f64,
}

#[derive(Deserialize)]
struct Shelf {
    results: Vec<Hit>,
    #[serde(default)]
    total_pages: u32,
}

/// A streaming platform, or one of the ways to pay for it.
#[derive(Debug, Clone, Deserialize)]
pub struct Provider {
    #[serde(rename = "provider_id")]
    pub id: u32,
    #[serde(rename = "provider_name")]
    pub name: String,
    #[serde(rename = "logo_path")]
    pub logo: Option<String>,
    /// Its place among those of each country, the best known first.
    #[serde(default, rename = "display_priorities")]
    pub places: HashMap<String, u32>,
}

#[derive(Deserialize)]
struct Providers {
    results: Vec<Provider>,
}

/// One page of what a platform offers, the most popular first.
pub struct Offers {
    pub ids: Vec<u32>,
    /// Of all these together.
    pub popularity: f64,
    /// There are no more pages than this.
    pub pages: u32,
}

#[derive(Deserialize)]
struct Season {
    #[serde(default)]
    episodes: Vec<SeasonEpisode>,
}

#[derive(Deserialize)]
struct SeasonEpisode {
    episode_number: u16,
    name: Option<String>,
    overview: Option<String>,
    runtime: Option<u16>,
    still_path: Option<String>,
    air_date: Option<String>,
}

fn filled(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn picture(path: Option<String>) -> Option<String> {
    filled(path).map(|p| format!("{PICTURES}{p}"))
}

fn year(date: Option<&str>) -> Option<u16> {
    date?.get(..4)?.parse().ok()
}

fn is_latin(name: &str) -> bool {
    name.chars().filter(|c| c.is_alphabetic()).all(|c| matches!(c as u32, 0..=0x024F | 0x1E00..=0x1EFF))
}

impl Item {
    fn into_known(self, kind: Kind, tmdb: u32, language: &str) -> Known {
        let translations = &self.translations.translations;
        let in_language = |to: &str, field: fn(&Translated) -> &Option<String>| {
            translations.iter().filter(|t| t.iso_639_1 == to).find_map(|t| filled(field(&t.data).clone()))
        };
        let title_in = |to: &str| in_language(to, |t| &t.title);
        // Without a translation they give the original title, which can be in
        // an alphabet that people here do not read.
        let ours = self.original_language == language || title_in(language).is_some() || is_latin(&self.title);
        let best = if ours { None } else { title_in("en") }.unwrap_or_else(|| self.title.clone());
        // People who read this title cannot read names in another alphabet.
        let latin = is_latin(&best);
        let readable = |p: &Person| !latin || is_latin(&p.name);
        let mut seen = BTreeSet::new();
        let titles = [best, self.title, self.original_title]
            .into_iter()
            .chain(self.alternative_titles.titles.into_iter().map(|t| t.title))
            .chain(translations.iter().filter_map(|t| t.data.title.clone()))
            .filter(|t| {
                let key = text::key(t);
                !key.is_empty() && seen.insert(key)
            })
            .collect();
        // They put the main genre first.
        let mut genres: Vec<&str> = Vec::new();
        for (_, ours) in self.genres.iter().flat_map(|g| GENRES.iter().filter(|(id, _)| *id == g.id)) {
            genres.extend(ours.iter().filter(|o| !genres.contains(o)).collect::<Vec<_>>());
        }
        let directors: Vec<String> = self
            .credits
            .crew
            .into_iter()
            .filter(|p| p.job == "Director" && readable(p))
            .map(|p| p.name)
            .take(3)
            .collect();
        let here = self.release_dates.strictest(|l| l == language);
        let for_children =
            genres.contains(&"family") && self.release_dates.strictest(|_| true).is_some_and(|a| a <= 10);
        let plot = filled(self.overview);
        let english_plot = if plot.is_none() { in_language("en", |t| &t.overview) } else { None };
        Known {
            kind,
            tmdb,
            titles,
            year: year(self.release_date.as_deref()),
            about: About {
                details: Details {
                    plot,
                    genres: genres.into_iter().map(str::to_owned).collect(),
                    cast: self.credits.cast.into_iter().filter(readable).map(|p| p.name).take(10).collect(),
                    director: filled(Some(directors.join(", "))),
                    minutes: self.runtime.filter(|m| *m > 0),
                    age: here,
                    backdrop: picture(self.backdrop_path),
                },
                english_plot,
                image: picture(self.poster_path),
                adult: self.adult,
                for_children,
                votes: self.vote_count,
                original: Some(match self.original_language.as_str() {
                    // Their own code for Cantonese, which files call Chinese.
                    "cn" => "zh".to_owned(),
                    _ => self.original_language,
                }),
            },
        }
    }
}

fn folder(kind: Kind) -> Result<&'static str> {
    match kind {
        Kind::Movie => Ok("movie"),
        Kind::Series => Ok("tv"),
        Kind::Live => bail!("channels are not in the metadata service"),
    }
}

impl Client {
    /// `token` can be either of the two kinds their site shows.
    pub fn new(address: &str, token: &str, language: &str) -> Result<Client> {
        let http = reqwest::Client::builder().user_agent("Canapp").timeout(Duration::from_secs(20)).build()?;
        Ok(Client {
            http,
            address: address.to_owned(),
            token: token.to_owned(),
            language: language.to_owned(),
            silent_until: Mutex::new(Instant::now()),
        })
    }

    /// Nothing if they do not have it.
    async fn ask<T: DeserializeOwned>(&self, path: &str, parameters: &[(&str, &str)]) -> Result<Option<T>> {
        let mut request = self.http.get(format!("{}/{path}", self.address));
        request = request.query(&[("language", self.language.as_str())]).query(parameters);
        request = match self.token.contains('.') {
            true => request.bearer_auth(&self.token),
            false => request.query(&[("api_key", &self.token)]),
        };
        for _ in 0..5 {
            let until = *self.silent_until.lock().unwrap();
            tokio::time::sleep_until(until).await;
            // An address can contain the token, so errors must not show it.
            let again = request.try_clone().context("a request without a body")?;
            let answer = again.send().await.map_err(reqwest::Error::without_url)?;
            match answer.status() {
                StatusCode::TOO_MANY_REQUESTS => {
                    let wait = answer.headers().get(reqwest::header::RETRY_AFTER);
                    let seconds = wait.and_then(|w| w.to_str().ok()?.parse().ok()).unwrap_or(5u64).clamp(1, 60);
                    *self.silent_until.lock().unwrap() = Instant::now() + Duration::from_secs(seconds);
                }
                StatusCode::NOT_FOUND => return Ok(None),
                StatusCode::UNAUTHORIZED => return Err(Refused.into()),
                _ => {
                    let answer = answer.error_for_status().map_err(reqwest::Error::without_url)?;
                    return Ok(Some(answer.json().await.map_err(reqwest::Error::without_url)?));
                }
            }
        }
        bail!("the metadata service is too busy")
    }

    /// Fails with `Refused` if the token is not valid.
    pub async fn check(&self) -> Result<()> {
        self.ask::<serde_json::Value>("authentication", &[]).await?;
        Ok(())
    }

    pub async fn about(&self, kind: Kind, id: u32) -> Result<Option<Known>> {
        let ratings = if kind == Kind::Movie { "release_dates" } else { "content_ratings" };
        let more = ("append_to_response", format!("credits,alternative_titles,translations,{ratings}"));
        let more = (more.0, more.1.as_str());
        let item: Option<Item> = self.ask(&format!("{}/{id}", folder(kind)?), &[more]).await?;
        Ok(item.map(|i| i.into_known(kind, id, &self.language)))
    }

    /// The few best results that may be this title.
    pub async fn search(&self, kind: Kind, name: &str, when: u16) -> Result<Vec<u32>> {
        let year_field = if kind == Kind::Movie { "year" } else { "first_air_date_year" };
        let parameters = [("query", name), (year_field, &when.to_string()), ("include_adult", "true")];
        let found: Option<Found> = self.ask(&format!("search/{}", folder(kind)?), &parameters).await?;
        let results = found.map_or(Vec::new(), |f| f.results);
        let near = |r: &&Hit| year(r.release_date.as_deref()).is_some_and(|y| y.abs_diff(when) <= 1);
        Ok(results.iter().filter(near).map(|r| r.id).take(4).collect())
    }

    /// The first of a list, which comes in pages of twenty.
    async fn listed(&self, path: &str, pages: u32) -> Result<Vec<u32>> {
        let mut ids = Vec::new();
        for page in 1..=pages {
            let shelf: Option<Shelf> = self.ask(path, &[("page", &page.to_string())]).await?;
            let Some(shelf) = shelf else { break };
            ids.extend(shelf.results.iter().map(|h| h.id));
            if page >= shelf.total_pages {
                break;
            }
        }
        Ok(ids)
    }

    /// What people look at this week.
    pub async fn popular(&self, kind: Kind) -> Result<Vec<u32>> {
        self.listed(&format!("trending/{}/week", folder(kind)?), 6).await
    }

    /// What those who liked this title also liked.
    pub async fn liked_with(&self, kind: Kind, id: u32) -> Result<Vec<u32>> {
        self.listed(&format!("{}/{id}/recommendations", folder(kind)?), 2).await
    }

    /// The streaming platforms of a country, those they show first at the front.
    pub async fn providers(&self, region: &str) -> Result<Vec<Provider>> {
        let mut all: Vec<Provider> = Vec::new();
        for kind in [Kind::Movie, Kind::Series] {
            let path = format!("watch/providers/{}", folder(kind)?);
            let some: Option<Providers> = self.ask(&path, &[("watch_region", region)]).await?;
            for p in some.into_iter().flat_map(|s| s.results) {
                if all.iter().all(|a| a.id != p.id) {
                    all.push(Provider { logo: picture(p.logo), ..p });
                }
            }
        }
        Ok(all)
    }

    /// What some of them offer with a subscription, or for free.
    pub async fn offers(&self, kind: Kind, region: &str, providers: &[u32], page: u32) -> Result<Offers> {
        let providers: Vec<String> = providers.iter().map(u32::to_string).collect();
        let parameters = [
            ("watch_region", region),
            ("with_watch_providers", &providers.join("|")),
            ("with_watch_monetization_types", "flatrate|free|ads"),
            ("sort_by", "popularity.desc"),
            ("page", &page.to_string()),
        ];
        let shelf: Option<Shelf> = self.ask(&format!("discover/{}", folder(kind)?), &parameters).await?;
        let Some(shelf) = shelf else { return Ok(Offers { ids: Vec::new(), popularity: 0.0, pages: 0 }) };
        Ok(Offers {
            ids: shelf.results.iter().map(|h| h.id).collect(),
            popularity: shelf.results.iter().map(|h| h.popularity).sum(),
            // They refuse to go further.
            pages: shelf.total_pages.min(500),
        })
    }

    /// The seasons they have, among those asked for.
    pub async fn seasons(&self, id: u32, seasons: &[u16]) -> Result<Vec<(u16, Vec<Episode>)>> {
        let mut all = Vec::new();
        for some in seasons.chunks(SEASONS_AT_ONCE) {
            let names: Vec<String> = some.iter().map(|n| format!("season/{n}")).collect();
            let answer: Option<HashMap<String, serde_json::Value>> =
                self.ask(&format!("tv/{id}"), &[("append_to_response", &names.join(","))]).await?;
            let mut answer = answer.unwrap_or_default();
            for (n, name) in some.iter().zip(&names) {
                let season = answer.remove(name).and_then(|s| serde_json::from_value::<Season>(s).ok());
                let episodes = season.into_iter().flat_map(|s| s.episodes).map(|e| Episode {
                    number: e.episode_number,
                    name: filled(e.name).as_deref().and_then(parse::episode_name),
                    plot: filled(e.overview),
                    minutes: e.runtime.filter(|m| *m > 0),
                    image: picture(e.still_path),
                    aired: filled(e.air_date),
                });
                all.push((*n, episodes.collect()));
            }
        }
        Ok(all)
    }
}
