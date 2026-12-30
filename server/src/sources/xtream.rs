//! Reading the catalogue of an Xtream-compatible source.

use crate::catalogue::entry::{Details, Entry, Episode, Kind, Programme, Technical};
use crate::catalogue::rules::Hdr;
use crate::sources::reach;
use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use jiff::Timestamp;
use jiff::tz::{Offset, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::Duration;

/// Never printed: it contains the password.
#[derive(Clone, Serialize, Deserialize)]
pub struct Login {
    pub url: String,
    pub username: String,
    pub password: String,
    /// It only reaches the internet: see `reach`.
    #[serde(skip)]
    pub public: bool,
}

/// What a source says about one film or series when asked.
pub struct About {
    pub details: Details,
    pub episodes: Vec<Episode>,
    pub technical: Option<Technical>,
}

pub struct Client {
    http: reqwest::Client,
    login: Login,
}

/// Sources write numbers as numbers or as text, and "nothing" as "", 0 or null.
fn text(v: &Value, field: &str) -> Option<String> {
    match v.get(field)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn number<T: std::str::FromStr + PartialEq + Default>(v: &Value, field: &str) -> Option<T> {
    text(v, field)?.parse().ok().filter(|n| *n != T::default())
}

fn entry(kind: Kind, v: &Value, categories: &HashMap<String, String>) -> Option<Entry> {
    let id_field = if kind == Kind::Series { "series_id" } else { "stream_id" };
    let archived = number::<u8>(v, "tv_archive").is_some();
    Some(Entry {
        kind,
        remote_id: text(v, id_field)?,
        name: text(v, "name")?,
        category: text(v, "category_id").and_then(|id| categories.get(&id).cloned()),
        tmdb: number(v, "tmdb_id").or_else(|| number(v, "tmdb")),
        guide: text(v, "epg_channel_id"),
        catchup_days: if archived { number(v, "tv_archive_duration").unwrap_or(1) } else { 0 },
        image: text(v, "stream_icon").or_else(|| text(v, "cover")),
        added: number(v, "added").or_else(|| number(v, "last_modified")),
        extension: text(v, "container_extension"),
        technical: None,
        // Only series come with these; a film's are asked for one by one.
        details: (kind == Kind::Series).then(|| details(v)),
    })
}

/// A list, or one text separated by commas or slashes.
fn list(v: &Value, field: &str) -> Vec<String> {
    let clean =
        |s: &str| s.split([',', '/']).map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect::<Vec<_>>();
    match v.get(field) {
        Some(Value::String(s)) => clean(s),
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).flat_map(clean).collect(),
        _ => Vec::new(),
    }
}

/// "01:45:00", or minutes as a number.
fn minutes(v: &Value) -> Option<u16> {
    if let Some(seconds) = number::<u32>(v, "duration_secs") {
        return u16::try_from(seconds.div_ceil(60)).ok();
    }
    if let Some(clock) = text(v, "duration").filter(|d| d.contains(':')) {
        let parts: Vec<u16> = clock.split(':').filter_map(|p| p.parse().ok()).collect();
        let total = parts.first()?.checked_mul(60)?.checked_add(*parts.get(1)?)?;
        return Some(total).filter(|m| *m > 0);
    }
    number(v, "runtime").or_else(|| number(v, "episode_run_time"))
}

fn details(v: &Value) -> Details {
    let first = |fields: &[&str]| fields.iter().find_map(|f| text(v, f));
    let some_list = |fields: &[&str]| fields.iter().map(|f| list(v, f)).find(|l| !l.is_empty()).unwrap_or_default();
    Details {
        plot: first(&["plot", "description", "overview"]),
        genres: some_list(&["genre", "genres"]),
        cast: some_list(&["cast", "actors"]),
        director: first(&["director"]),
        minutes: minutes(v),
        age: None,
        backdrop: match v.get("backdrop_path") {
            Some(Value::Array(images)) => images.iter().find_map(Value::as_str).map(str::to_owned),
            _ => first(&["backdrop_path", "backdrop"]),
        }
        .filter(|url| url.starts_with("http")),
    }
}

/// What a source found in a file, if it looked.
fn technical(info: &Value) -> Option<Technical> {
    let (video, audio) = (info.get("video")?, info.get("audio").unwrap_or(&Value::Null));
    Some(Technical {
        video_codec: Some(text(video, "codec_name")?),
        width: number(video, "width"),
        hdr: text(video, "color_transfer").and_then(|t| Hdr::stored_as(&t)),
        audio_codec: text(audio, "codec_name"),
        audio_channels: number(audio, "channels"),
        kbps: number(info, "bitrate"),
        languages: Vec::new(),
        subtitles: None,
    })
}

fn each_episode(v: &Value) -> impl Iterator<Item = (Option<u16>, &Value)> {
    // Seasons are the keys of an object, or a list of lists.
    let seasons: Vec<(Option<u16>, &Value)> = match v.get("episodes") {
        Some(Value::Object(seasons)) => seasons.iter().map(|(n, list)| (n.parse().ok(), list)).collect(),
        Some(Value::Array(seasons)) => seasons.iter().map(|list| (None, list)).collect(),
        _ => Vec::new(),
    };
    seasons.into_iter().flat_map(|(season, list)| list.as_array().into_iter().flatten().map(move |e| (season, e)))
}

fn episodes(v: &Value) -> Vec<Episode> {
    let mut episodes: Vec<Episode> = each_episode(v)
        .filter_map(|(season, e)| {
            let info = e.get("info").unwrap_or(&Value::Null);
            let about = details(info);
            Some(Episode {
                remote_id: text(e, "id")?,
                season: text(e, "season").and_then(|s| s.parse().ok()).or(season).unwrap_or(1),
                number: number(e, "episode_num")?,
                name: text(e, "title"),
                plot: about.plot,
                minutes: about.minutes,
                image: text(info, "movie_image"),
                extension: text(e, "container_extension"),
            })
        })
        .collect();
    episodes.sort_by_key(|e| (e.season, e.number));
    episodes
}

/// The clock a source uses in the addresses of past programmes.
fn zone(info: &Value) -> TimeZone {
    let named = text(info, "timezone").and_then(|name| TimeZone::get(&name).ok());
    named.unwrap_or_else(|| {
        // Its clock on the wall, against the time everywhere.
        let ahead = (|| {
            let wall: jiff::civil::DateTime = text(info, "time_now")?.parse().ok()?;
            let wall = wall.to_zoned_datetime(TimeZone::UTC).ok()?.timestamp().as_second();
            let ahead = wall - number::<i64>(info, "timestamp_now")?;
            Offset::from_seconds(i32::try_from((ahead + 450).div_euclid(900) * 900).ok()?).ok()
        })();
        TimeZone::fixed(ahead.unwrap_or(Offset::UTC))
    })
}

fn programme(v: &Value, guide: &str) -> Option<Programme> {
    // Sources encode these texts, except those that do not.
    let decoded = |field: &str| {
        let written = text(v, field)?;
        let plain = BASE64_STANDARD.decode(&written).ok().and_then(|b| String::from_utf8(b).ok());
        Some(plain.unwrap_or(written).trim().to_owned()).filter(|t| !t.is_empty())
    };
    Some(Programme {
        guide: guide.to_owned(),
        start: number(v, "start_timestamp")?,
        stop: number(v, "stop_timestamp")?,
        title: decoded("title")?,
        subtitle: None,
        description: decoded("description"),
    })
}

impl Client {
    pub fn new(login: Login) -> Result<Client> {
        let http = reach::builder(login.public)
            .user_agent("Canapp")
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .build()?;
        Ok(Client { http, login })
    }

    /// `what` names the request in error messages, because addresses contain
    /// the password and must never appear there.
    async fn ask(&self, file: &str, parameters: &[(&str, &str)], what: &str) -> Result<reqwest::Response> {
        let url = format!("{}/{file}", self.login.url.trim_end_matches('/'));
        let mut url = reqwest::Url::parse(&url).context("source address")?;
        url.query_pairs_mut()
            .append_pair("username", &self.login.username)
            .append_pair("password", &self.login.password)
            .extend_pairs(parameters);
        let answer = self.http.get(url).send().await.and_then(|r| r.error_for_status());
        answer.map_err(reqwest::Error::without_url).with_context(|| format!("asking for {what}"))
    }

    async fn get(&self, action: &str) -> Result<Value> {
        let answer = self.ask("player_api.php", &[("action", action)], action).await?;
        answer.json().await.map_err(reqwest::Error::without_url).with_context(|| format!("reading {action}"))
    }

    async fn list(&self, action: &str) -> Result<Vec<Value>> {
        match self.get(action).await? {
            Value::Array(rows) => Ok(rows),
            v if v.pointer("/user_info/auth").is_some_and(|a| a == 0 || a == "0") => {
                bail!("the source refused the login")
            }
            _ => bail!("{action}: expected a list"),
        }
    }

    /// The whole catalogue, or an error: never a part of it. Requests go one at
    /// a time, because many sources refuse parallel ones.
    pub async fn catalogue(&self) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for (kind, categories, items) in [
            (Kind::Movie, "get_vod_categories", "get_vod_streams"),
            (Kind::Series, "get_series_categories", "get_series"),
            (Kind::Live, "get_live_categories", "get_live_streams"),
        ] {
            let categories: HashMap<String, String> = self
                .list(categories)
                .await?
                .iter()
                .filter_map(|c| Some((text(c, "category_id")?, text(c, "category_name")?)))
                .collect();
            entries.extend(self.list(items).await?.iter().filter_map(|v| entry(kind, v, &categories)));
        }
        Ok(entries)
    }

    /// Everything the source knows about one film or series.
    pub async fn about(&self, kind: Kind, remote_id: &str) -> Result<About> {
        let (action, field) = match kind {
            Kind::Movie => ("get_vod_info", "vod_id"),
            Kind::Series => ("get_series_info", "series_id"),
            Kind::Live => bail!("channels have no details"),
        };
        let answer = self.ask("player_api.php", &[("action", action), (field, remote_id)], action).await?;
        let answer: Value =
            answer.json().await.map_err(reqwest::Error::without_url).with_context(|| format!("reading {action}"))?;
        let info = answer.get("info").unwrap_or(&Value::Null);
        Ok(About {
            details: details(info),
            episodes: episodes(&answer),
            // The files of a series are nearly always alike.
            technical: technical(info).or_else(|| each_episode(&answer).find_map(|(_, e)| technical(e.get("info")?))),
        })
    }

    /// The programmes of one channel, also those of the past days.
    pub async fn programmes(&self, remote_id: &str, guide: &str) -> Result<Vec<Programme>> {
        let action = "get_simple_data_table";
        let answer = self.ask("player_api.php", &[("action", action), ("stream_id", remote_id)], action).await?;
        let answer: Value =
            answer.json().await.map_err(reqwest::Error::without_url).with_context(|| format!("reading {action}"))?;
        let list = answer.get("epg_listings").and_then(Value::as_array);
        let read = list.into_iter().flatten().filter_map(|v| programme(v, guide));
        Ok(read.filter(|p| p.stop > p.start).collect())
    }

    pub async fn zone(&self) -> Result<TimeZone> {
        let answer = self.ask("player_api.php", &[], "its clock").await?;
        let answer: Value = answer.json().await.map_err(reqwest::Error::without_url).context("reading its clock")?;
        Ok(zone(answer.get("server_info").unwrap_or(&Value::Null)))
    }

    /// Writes the TV guide to a file, since it can be larger than the memory.
    pub async fn guide(&self, to: &mut (impl std::io::Write + Send)) -> Result<()> {
        let mut answer = self.ask("xmltv.php", &[], "the guide").await?;
        while let Some(part) = answer.chunk().await.map_err(reqwest::Error::without_url).context("reading the guide")? {
            to.write_all(&part)?;
        }
        Ok(())
    }
}

impl Login {
    /// Whether the address is one, and of those that it may reach.
    pub fn is_allowed(&self) -> bool {
        let url = reqwest::Url::parse(&self.url).ok().filter(|url| ["http", "https"].contains(&url.scheme()));
        url.is_some_and(|url| !self.public || reach::may_be_public(&url))
    }

    /// Names the subscription without giving anything of it away.
    pub fn subscription(&self) -> String {
        let place = reqwest::Url::parse(&self.url).map_or_else(|_| self.url.clone(), String::from);
        let all = [place.trim_end_matches('/'), &self.username, &self.password];
        BASE64_STANDARD.encode(Sha256::digest(serde_json::to_vec(&all).expect("only texts")))
    }

    /// What a channel showed for some minutes, from a time in Unix seconds that
    /// is a whole minute. Contains the password too.
    pub fn replay(&self, remote_id: &str, from: i64, minutes: i64, zone: &TimeZone) -> Result<String> {
        let from = Timestamp::from_second(from)?.to_zoned_datetime(zone.clone()).strftime("%Y-%m-%d:%H-%M").to_string();
        self.address(&[
            "timeshift",
            &self.username,
            &self.password,
            &minutes.to_string(),
            &from,
            &format!("{remote_id}.ts"),
        ])
    }

    fn address(&self, path: &[&str]) -> Result<String> {
        let mut url = reqwest::Url::parse(&self.url).context("source address")?;
        url.path_segments_mut().map_err(|()| anyhow::anyhow!("source address"))?.pop_if_empty().extend(path);
        Ok(url.into())
    }

    /// Contains the password: for the player only, never for people or logs.
    pub fn stream(&self, kind: Kind, remote_id: &str, extension: Option<&str>) -> Result<String> {
        let folder = match kind {
            Kind::Movie => "movie",
            Kind::Series => "series",
            Kind::Live => "live",
        };
        let file = format!("{remote_id}.{}", extension.unwrap_or(if kind == Kind::Live { "ts" } else { "mkv" }));
        self.address(&[folder, &self.username, &self.password, &file])
    }
}
