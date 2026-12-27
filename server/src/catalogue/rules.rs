//! Naming habits of sources, loaded from data.

use crate::catalogue::text;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Sd,
    Hd,
    Fhd,
    Uhd,
}

/// The most precise word last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Hdr {
    Hdr10,
    Hdr10Plus,
    DolbyVision,
}

impl Hdr {
    /// By how a file stores light, in FFmpeg's words.
    pub fn stored_as(transfer: &str) -> Option<Hdr> {
        matches!(transfer, "smpte2084" | "arib-std-b67").then_some(Hdr::Hdr10)
    }
}

/// What a label says about a version.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct Label {
    pub quality: Option<Quality>,
    pub hdr: Option<Hdr>,
    #[serde(default)]
    pub subtitled: bool,
    #[serde(default)]
    pub multi_audio: bool,
}

impl Label {
    /// Adds what `other` knows, keeping what is already known.
    pub fn complete_with(&mut self, other: Label) {
        self.quality = self.quality.or(other.quality);
        self.hdr = self.hdr.or(other.hdr);
        self.subtitled |= other.subtitled;
        self.multi_audio |= other.multi_audio;
    }
}

#[derive(Deserialize)]
struct LabelRule {
    words: Vec<String>,
    #[serde(flatten)]
    label: Label,
}

/// What a sound or subtitle track is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Purpose {
    /// Everything that is said.
    #[default]
    Everything,
    /// Subtitles for only what is not in the language of the sound: a foreign
    /// conversation, a sign. Files call them "forced".
    Forced,
    /// Subtitles that also tell the noises.
    Hearing,
    /// Sound that also tells what the picture shows.
    Described,
    /// The makers talking about the film.
    Commentary,
}

#[derive(Deserialize)]
struct TrackRule {
    purpose: Purpose,
    words: Vec<String>,
}

#[derive(Deserialize)]
struct Events {
    patterns: Vec<String>,
}

#[derive(Deserialize)]
struct Platforms {
    ignored: Vec<String>,
    variants: Vec<String>,
    names: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct File {
    markets: BTreeMap<String, Vec<String>>,
    label: Vec<LabelRule>,
    track: Vec<TrackRule>,
    spoken: BTreeMap<String, Vec<String>>,
    accents: BTreeMap<String, BTreeMap<String, Vec<String>>>,
    events: Events,
    adult: Words,
    genres: BTreeMap<String, Vec<String>>,
    topic: Vec<Topic>,
    regions: HashMap<String, String>,
    platforms: Platforms,
}

#[derive(Deserialize)]
struct Words {
    words: Vec<String>,
}

#[derive(Deserialize)]
struct Topic {
    id: String,
    words: Vec<String>,
}

struct TopicPhrase {
    id: String,
    words: Vec<String>,
    /// Only as the last thing the category says.
    last: bool,
}

pub struct Rules {
    markets: HashMap<String, String>,
    /// Phrases as words, longest first.
    labels: Vec<(Vec<String>, Label)>,
    purposes: Vec<(Vec<String>, Purpose)>,
    /// Words, language.
    spoken: Vec<(Vec<String>, String)>,
    /// Language, words, market.
    accents: Vec<(String, Vec<String>, String)>,
    events: Vec<Vec<String>>,
    adult: Vec<Vec<String>>,
    genres: Vec<(String, Vec<String>)>,
    topics: Vec<TopicPhrase>,
    /// Market, country code.
    regions: HashMap<String, String>,
    no_platforms: Vec<Vec<String>>,
    platform_variants: Vec<Vec<String>>,
    /// Words, the name to show.
    platform_names: Vec<(Vec<String>, String)>,
}

fn phrase(s: &str) -> Vec<String> {
    s.split('#')
        .map(|part| text::key(part).split_whitespace().map(str::to_owned).collect::<Vec<_>>())
        .collect::<Vec<_>>()
        .join(&"#".to_owned())
}

fn matches(pattern: &[String], words: &[&str]) -> bool {
    pattern.len() == words.len()
        && pattern.iter().zip(words).all(|(p, w)| if p == "#" { w.chars().all(char::is_numeric) } else { p == w })
}

fn contains(words: &[&str], pattern: &[String]) -> bool {
    words.windows(pattern.len()).any(|w| matches(pattern, w))
}

impl Rules {
    pub fn parse(toml: &str) -> Result<Rules> {
        let file: File = toml::from_str(toml).context("naming rules")?;
        let mut labels: Vec<_> = file
            .label
            .into_iter()
            .flat_map(|rule| rule.words.into_iter().map(move |w| (phrase(&w), rule.label)))
            .collect();
        labels.sort_by_key(|(words, _)| std::cmp::Reverse(words.len()));
        Ok(Rules {
            markets: file
                .markets
                .into_iter()
                .flat_map(|(market, names)| names.into_iter().map(move |n| (n, market.clone())))
                .collect(),
            labels,
            purposes: file
                .track
                .into_iter()
                .flat_map(|rule| rule.words.into_iter().map(move |w| (phrase(&w), rule.purpose)))
                .collect(),
            spoken: file
                .spoken
                .into_iter()
                .flat_map(|(language, words)| words.into_iter().map(move |w| (phrase(&w), language.clone())))
                .collect(),
            accents: file
                .accents
                .into_iter()
                .flat_map(|(language, markets)| {
                    markets.into_iter().flat_map(move |(market, words)| {
                        let language = language.clone();
                        words.into_iter().map(move |w| (language.clone(), phrase(&w), market.clone()))
                    })
                })
                .collect(),
            events: file.events.patterns.iter().map(|p| phrase(p)).collect(),
            adult: file.adult.words.iter().map(|p| phrase(p)).collect(),
            genres: file
                .genres
                .into_iter()
                .flat_map(|(genre, words)| words.into_iter().map(move |w| (genre.clone(), phrase(&w))))
                .collect(),
            topics: file
                .topic
                .into_iter()
                .flat_map(|t| {
                    t.words.into_iter().map(move |w| TopicPhrase {
                        id: t.id.clone(),
                        last: w.starts_with('='),
                        words: phrase(w.trim_start_matches('=')),
                    })
                })
                .collect(),
            regions: file.regions,
            no_platforms: file.platforms.ignored.iter().map(|p| phrase(p)).collect(),
            platform_variants: file.platforms.variants.iter().map(|p| phrase(p)).collect(),
            platform_names: file
                .platforms
                .names
                .into_iter()
                .flat_map(|(name, words)| words.into_iter().map(move |w| (phrase(&w), name.clone())))
                .collect(),
        })
    }

    /// The country of a market, as others write it: "GB".
    pub fn region(&self, market: &str) -> String {
        self.regions.get(market).cloned().unwrap_or_else(|| market.to_uppercase())
    }

    /// What people call a streaming platform, whichever way they pay for it.
    /// Nothing if it is not one.
    pub fn platform(&self, name: &str) -> Option<String> {
        let key = text::key(name);
        let mut words: Vec<&str> = key.split(' ').collect();
        if self.no_platforms.iter().any(|p| contains(&words, p)) {
            return None;
        }
        let mut written: Vec<&str> = name.split_whitespace().collect();
        loop {
            if let Some((_, shown)) = self.platform_names.iter().find(|(p, _)| matches(p, &words)) {
                return Some(shown.clone());
            }
            let ends = |p: &&Vec<String>| p.len() < words.len() && matches(p, &words[words.len() - p.len()..]);
            let Some(more) = self.platform_variants.iter().filter(ends).map(Vec::len).max() else { break };
            words.truncate(words.len() - more);
            written.truncate(written.len().saturating_sub(more));
        }
        Some(written.join(" ")).filter(|n| !n.is_empty())
    }

    pub fn markets(&self) -> BTreeSet<&str> {
        self.markets.values().map(String::as_str).collect()
    }

    pub fn market(&self, prefix: &str) -> Option<&str> {
        self.markets.get(prefix).map(String::as_str)
    }

    /// The label at the end of `words`, and how many words it takes.
    pub fn trailing_label(&self, words: &[&str]) -> Option<(usize, Label)> {
        self.labels.iter().find_map(|(pattern, label)| {
            let start = words.len().checked_sub(pattern.len())?;
            matches(pattern, &words[start..]).then_some((pattern.len(), *label))
        })
    }

    /// Everything the labels found anywhere in `words` say together.
    pub fn labels_in(&self, words: &[&str]) -> Label {
        let mut found = Label::default();
        let mut taken = vec![false; words.len()];
        for (pattern, label) in &self.labels {
            for start in 0..(words.len() + 1).saturating_sub(pattern.len()) {
                let range = start..start + pattern.len();
                if !taken[range.clone()].contains(&true) && matches(pattern, &words[range.clone()]) {
                    taken[range].fill(true);
                    found.complete_with(*label);
                }
            }
        }
        found
    }

    /// Is this only labels, such as "MULTI 4K"?
    pub fn whole_label(&self, words: &[&str]) -> Option<Label> {
        let mut found = Label::default();
        let mut rest = words;
        while !rest.is_empty() {
            let (n, label) = self.trailing_label(rest)?;
            found.complete_with(label);
            rest = &rest[..rest.len() - n];
        }
        (!words.is_empty()).then_some(found)
    }

    /// `words` are those of the name of a track.
    pub fn purpose(&self, words: &[&str]) -> Option<Purpose> {
        self.purposes.iter().find(|(p, _)| contains(words, p)).map(|(_, purpose)| *purpose)
    }

    /// The language a track is in, by what it is called.
    pub fn spoken(&self, words: &[&str]) -> Option<&str> {
        self.spoken.iter().find(|(p, _)| contains(words, p)).map(|(_, language)| language.as_str())
    }

    /// The market a track is made for, such as "ca" for Canadian French.
    pub fn accent(&self, language: &str, words: &[&str]) -> Option<&str> {
        self.accents.iter().find(|(l, p, _)| l == language && contains(words, p)).map(|(_, _, market)| market.as_str())
    }

    pub fn is_event(&self, words: &[&str]) -> bool {
        self.events.iter().any(|p| contains(words, p))
    }

    pub fn is_adult(&self, words: &[&str]) -> bool {
        self.adult.iter().any(|p| contains(words, p))
    }

    pub fn genres(&self, words: &[&str]) -> BTreeSet<String> {
        self.genres.iter().filter(|(_, p)| contains(words, p)).map(|(genre, _)| genre.clone()).collect()
    }

    /// `category` and `name` are the words of a channel's category and name.
    pub fn topic(&self, category: &[&str], name: &[&str]) -> Option<&str> {
        // What is left once countries and qualities are taken away.
        let mut left = category.to_vec();
        while let Some((n, _)) = self.trailing_label(&left) {
            left.truncate(left.len() - n);
        }
        self.topics
            .iter()
            .find(|t| match t.last {
                true => left.ends_with(&t.words.iter().map(String::as_str).collect::<Vec<_>>()),
                false => contains(category, &t.words) || contains(name, &t.words),
            })
            .map(|t| t.id.as_str())
    }
}

impl Default for Rules {
    fn default() -> Self {
        Rules::parse(include_str!("rules.toml")).expect("built-in naming rules are valid")
    }
}
