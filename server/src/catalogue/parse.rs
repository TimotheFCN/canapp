//! From a source entry to facts: title, year, market, quality.

use crate::catalogue::entry::{Entry, Kind};
use crate::catalogue::rules::{Hdr, Label, Quality, Rules};
use crate::catalogue::text;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// Where a fact comes from, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Evidence {
    /// A word in the name or category.
    Label,
    /// Technical details given by the source.
    Declared,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    pub title: String,
    /// `title` in comparable form. Empty for a film without a name.
    pub key: String,
    pub year: Option<u16>,
    pub market: Option<String>,
    pub quality: Option<(Quality, Evidence)>,
    pub hdr: Option<Hdr>,
    pub subtitled: bool,
    pub multi_audio: bool,
    /// A channel that only broadcasts during events.
    pub event: bool,
    pub adult: bool,
    /// What a film or series belongs to, or what a channel is about.
    pub genres: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reading {
    /// Decoration between channels, such as "--- SPORTS ---".
    Separator,
    Item(Facts),
}

macro_rules! regex {
    ($re:literal) => {{
        static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new($re).unwrap());
        &*RE
    }};
}

/// The market of channels that say they are from somewhere we do not know.
pub const ELSEWHERE: &str = "other";

/// Where a channel is from and its name, when `split_market` does not know:
/// "DE-4K | Name" is from "DE". Whatever else stands there is a language, a region
/// or a sport: it stays in the name, and is not from the country of the source.
fn elsewhere<'a>(name: &'a str, rules: &Rules) -> Option<(String, &'a str)> {
    let c = regex!(r"^[\s|\[(]*(\p{Lu}[\p{Lu}\d -]{1,14}?)\s*[|\])]+\s*(\S.*)$").captures(name)?;
    let only_labels = |s: &str| rules.whole_label(&text::key(s).split_whitespace().collect::<Vec<_>>()).is_some();
    // "MULTI | Name", "Name | HD"
    if only_labels(&c[1]) || only_labels(&c[2]) {
        return None;
    }
    let first = c[1].split('-').next().and_then(|first| rules.market(first));
    Some(match first {
        Some(market) => (market.to_owned(), c.get(2).unwrap().as_str()),
        None => (ELSEWHERE.to_owned(), name),
    })
}

/// Splits "FR | Name", "|FR| Name", "[FR] Name" or "FR - Name".
fn split_market<'a>(name: &'a str, rules: &Rules) -> (Option<String>, &'a str) {
    let re = regex!(r"^[\s|\[(]*([\p{Lu}][\p{Lu}-]{1,5})(?:\s*[|\]):]+\s*|\s+-\s+)(.*)$");
    match re.captures(name) {
        Some(c) => match rules.market(&c[1]) {
            Some(market) => (Some(market.to_owned()), c.get(2).unwrap().as_str()),
            None => (None, name),
        },
        None => (None, name),
    }
}

/// Sources sometimes leave their own number in front: "543913-Name".
fn strip_leading_id(name: &str, tmdb: Option<u32>) -> &str {
    match regex!(r"^(\d+)-(\S.*)$").captures(name) {
        Some(c) if c[1] == *"0" || c[1].parse().ok() == tmdb => c.get(2).unwrap().as_str(),
        _ => name,
    }
}

fn is_year(word: &str) -> bool {
    regex!(r"^(?:18[89]|19\d|20\d)\d$").is_match(word)
}

fn declared_quality(entry: &Entry) -> Option<Quality> {
    let t = entry.technical.as_ref()?;
    // Some sources describe the cover picture instead of the film.
    if matches!(t.video_codec.as_deref(), Some("mjpeg" | "png" | "bmp" | "gif")) {
        return None;
    }
    // By width, since wide films have fewer lines than their format's name.
    match t.width? {
        0 => None,
        3000.. => Some(Quality::Uhd),
        1700.. => Some(Quality::Fhd),
        1200.. => Some(Quality::Hd),
        _ => Some(Quality::Sd),
    }
}

/// Some names went through a web page, even twice: "L&#38;#39;Atelier".
fn without_codes(name: &str) -> String {
    let mut name = name.to_owned();
    for _ in 0..3 {
        let code = |c: &regex::Captures| quick_xml::escape::unescape(&c[0]).map_or(c[0].to_owned(), Cow::into_owned);
        match regex!(r"&(?:#\d+|amp|quot|apos|lt|gt);").replace_all(&name, code) {
            Cow::Owned(plain) => name = plain,
            Cow::Borrowed(_) => break,
        }
    }
    name
}

pub fn read(entry: &Entry, rules: &Rules, default_market: Option<&str>) -> Reading {
    let name: String = without_codes(&entry.name).nfkc().collect();
    if entry.kind == Kind::Live && regex!(r"^[\s\-=#*_▬═★●▼►◄■]{3,}.*[\s\-=#*_▬═★●▼►◄■]{3,}$").is_match(&name)
    {
        return Reading::Separator;
    }
    let category: String = entry.category.as_deref().unwrap_or("").nfkc().collect();
    let (market, rest) = split_market(name.trim(), rules);
    let away = (entry.kind == Kind::Live && market.is_none()).then(|| elsewhere(name.trim(), rules)).flatten();
    let (market, rest) = match &away {
        Some((from, rest)) if from != ELSEWHERE => (Some(from.clone()), *rest),
        _ => (market, rest),
    };
    let market = market
        .or_else(|| split_market(&category, rules).0)
        .or(away.map(|(from, _)| from))
        .or_else(|| default_market.map(str::to_owned));
    let mut label = Label::default();
    // "MULTI | Name"
    let rest = match rest.split_once(" | ") {
        Some((front, name)) => match rules.whole_label(&text::key(front).split_whitespace().collect::<Vec<_>>()) {
            Some(l) => {
                label = l;
                name
            }
            None => rest,
        },
        None => rest,
    };
    let mut rest = strip_leading_id(rest, entry.tmdb).to_owned();

    let mut year: Option<u16> = None;
    let mut event = false;
    // Notes in brackets: a year, a label, or a remark about events. Anything
    // else is part of the title.
    let notes = regex!(r"\(([^()]*)\)|\[([^\[\]]*)\]|\|([^|]*)\|");
    rest = notes
        .replace_all(&rest.clone(), |c: &regex::Captures| {
            let note = c.iter().skip(1).flatten().next().map_or("", |m| m.as_str());
            let note_key = text::key(note);
            let mut words: Vec<&str> = note_key.split_whitespace().collect();
            if entry.kind != Kind::Live && is_year(&note_key) {
                year = note_key.parse().ok();
                return " ".to_owned();
            }
            if entry.kind == Kind::Live && rules.is_event(&words) {
                event = true;
                return " ".to_owned();
            }
            // "(4K 2025)"
            let noted_year =
                words.last().filter(|w| entry.kind != Kind::Live && is_year(w)).and_then(|w| w.parse().ok());
            if noted_year.is_some() {
                words.pop();
            }
            match rules.whole_label(&words) {
                Some(l) => {
                    label.complete_with(l);
                    year = noted_year.or(year);
                    " ".to_owned()
                }
                None => c[0].to_owned(),
            }
        })
        .into_owned();
    if entry.kind != Kind::Live
        && let Some(c) = regex!(r"^(.*\S)\s+[-|]\s+((?:19|20)\d\d)\s*$").captures(&rest.clone())
        && year.is_none_or(|y| c[2] == y.to_string())
    {
        year = c[2].parse().ok();
        rest = c[1].to_owned();
    }
    // Labels at the end, as long as a title remains.
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    loop {
        // A written word can be several key words ("HDR10+"), so match on keys.
        let found = (1..words.len().min(5)).rev().find_map(|n| {
            let tail = text::key(&words[words.len() - n..].join(" "));
            let tail: Vec<&str> = tail.split_whitespace().collect();
            rules.trailing_label(&tail).filter(|(len, _)| *len == tail.len()).map(|(_, l)| (n, l))
        });
        let Some((n, l)) = found else { break };
        label.complete_with(l);
        words.truncate(words.len() - n);
        // "Name MULTI - DOLBY ATMOS", "Name UHD / HDR"
        if words.len() > 1 && matches!(words.last(), Some(&("-" | "/" | "|" | "||"))) {
            words.pop();
        }
    }
    let title = words.join(" ").trim_matches(|c: char| c == '|' || c == '-' || c.is_whitespace()).to_owned();
    let key = text::key(&title);
    let title = if title.is_empty() { name.trim().to_owned() } else { title };

    let category_key = text::key(&category);
    let category_words: Vec<&str> = category_key.split_whitespace().collect();
    let title_words: Vec<&str> = key.split(' ').collect();
    label.complete_with(rules.labels_in(&category_words));
    event |= entry.kind == Kind::Live && rules.is_event(&title_words);
    let genres = match entry.kind {
        Kind::Live => rules.topic(&category_words, &title_words).map(str::to_owned).into_iter().collect(),
        _ => {
            let mut genres = rules.genres(&category_words);
            for genre in entry.details.iter().flat_map(|d| &d.genres) {
                genres.extend(rules.genres(&text::key(genre).split_whitespace().collect::<Vec<_>>()));
            }
            genres
        }
    };

    Reading::Item(Facts {
        genres,
        // Only the category: "xXx" is also an ordinary film.
        adult: rules.is_adult(&category_words),
        key,
        title,
        year,
        market,
        quality: declared_quality(entry)
            .map(|q| (q, Evidence::Declared))
            .or(label.quality.map(|q| (q, Evidence::Label))),
        hdr: label.hdr.max(entry.technical.as_ref().and_then(|t| t.hdr)),
        subtitled: label.subtitled,
        multi_audio: label.multi_audio,
        event,
    })
}

/// The name of an episode, without the series and number many sources put in
/// front of it. Nothing if that was all there was.
pub fn episode_name(name: &str) -> Option<String> {
    let rest = match regex!(r"(?i)^.*\bS\d+\s*E\d+\b[\s\-:.|]*").find(name) {
        Some(number) => &name[number.end()..],
        None => name,
    };
    let rest = rest.trim();
    let only_number = regex!(r"(?i)^(?:[eé]pisode|folge|episodio|ep\.?)?\s*\d*$").is_match(rest);
    (!only_number).then(|| rest.to_owned())
}
