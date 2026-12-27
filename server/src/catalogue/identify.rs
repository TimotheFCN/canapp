//! Deciding which entries are the same film, series or channel.
//!
//! A supplied ID is a claim, not a fact. When in doubt, entries stay apart: a
//! duplicate is annoying, but opening the wrong film is worse.

use crate::catalogue::entry::Kind;
use crate::catalogue::parse::Facts;
use crate::catalogue::text;
use crate::metadata::tmdb::About;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The stable identity of a title. Progress and favourites hang on it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Identity {
    Tmdb(Kind, u32),
    /// No trusted ID: the name and year are the identity.
    Name(Kind, String, Option<u16>),
    Channel {
        market: Option<String>,
        key: String,
    },
}

impl std::fmt::Display for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Identity::Tmdb(kind, id) => write!(f, "{}:tmdb:{id}", kind.as_str()),
            Identity::Name(kind, key, year) => {
                write!(f, "{}:name:{key}:{}", kind.as_str(), year.map_or(String::new(), |y| y.to_string()))
            }
            Identity::Channel { market, key } => write!(f, "live:{}:{key}", market.as_deref().unwrap_or("")),
        }
    }
}

/// The kind and ID in the text of an `Identity::Tmdb`.
pub fn tmdb_of(title_id: &str) -> Option<(Kind, u32)> {
    let (kind, id) = title_id.split_once(":tmdb:")?;
    Some((Kind::ALL.into_iter().find(|k| k.as_str() == kind)?, id.parse().ok()?))
}

/// Why a person may want to look at a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Doubt {
    /// The supplied ID belongs to another title and was ignored.
    WrongId,
    /// The ID was kept because the year agrees, but the title is different. It
    /// may be a translation.
    OtherTitle,
    /// Once opened, it was much shorter or longer than the title it claims.
    OtherLength,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub identity: Identity,
    pub doubt: Option<Doubt>,
}

/// What the metadata service says about an ID.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Known {
    pub kind: Kind,
    pub tmdb: u32,
    /// Best name first, then original and alternative titles.
    pub titles: Vec<String>,
    pub year: Option<u16>,
    #[serde(default)]
    pub about: About,
}

/// Known titles, with their names in comparable form.
#[derive(Default)]
pub struct Reference {
    by_id: HashMap<(Kind, u32), (Known, Vec<String>)>,
    /// IDs the metadata service does not have.
    missing: HashSet<(Kind, u32)>,
}

impl FromIterator<Known> for Reference {
    fn from_iter<T: IntoIterator<Item = Known>>(iter: T) -> Self {
        let mut r = Reference::default();
        for known in iter {
            r.insert(known.kind, known.tmdb, Some(known));
        }
        r
    }
}

impl Reference {
    pub fn insert(&mut self, kind: Kind, tmdb: u32, known: Option<Known>) {
        match known {
            Some(known) => {
                let keys = known.titles.iter().map(|t| text::key(t)).collect();
                self.by_id.insert((kind, tmdb), (known, keys));
            }
            None => {
                self.missing.insert((kind, tmdb));
            }
        }
    }

    pub fn get(&self, kind: Kind, tmdb: u32) -> Option<&Known> {
        self.by_id.get(&(kind, tmdb)).map(|(known, _)| known)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Agreement {
    Yes,
    YearOnly,
    No,
}

/// Is this what `known` describes?
pub fn is_about(known: &Known, key: &str, year: Option<u16>) -> bool {
    known.titles.iter().any(|t| agree(key, year, &text::key(t), known.year) == Agreement::Yes)
}

/// Is a film that lasts this long another one? Longer cuts exist, and some
/// countries play films 4 % faster.
pub fn is_other_length(minutes: u16, seconds: u32) -> bool {
    let share = f64::from(seconds) / 60.0 / f64::from(minutes.max(1));
    !(0.8..1.4).contains(&share)
}

/// Do two (name, year) pairs describe one title?
fn agree(name: &str, year: Option<u16>, other: &str, other_year: Option<u16>) -> Agreement {
    // Some entries have no name at all. Nothing speaks against their ID.
    if name.is_empty() {
        return Agreement::Yes;
    }
    let gap = year.zip(other_year).map(|(a, b)| a.abs_diff(b));
    match gap {
        // Release years differ by one between countries.
        Some(0..=1) if text::similar(name, other) => Agreement::Yes,
        Some(0..=1) => Agreement::YearOnly,
        Some(2..=3) if text::nearly_equal(name, other) => Agreement::Yes,
        None if text::nearly_equal(name, other) => Agreement::Yes,
        _ => Agreement::No,
    }
}

fn most_common<T: Ord>(items: impl Iterator<Item = T>) -> Option<T> {
    let mut counts: BTreeMap<T, usize> = BTreeMap::new();
    for item in items {
        *counts.entry(item).or_default() += 1;
    }
    // Ties go to the smallest, so that the order of entries never matters.
    counts.into_iter().rev().max_by_key(|(_, n)| *n).map(|(item, _)| item)
}

/// Which IDs a name and year stand for.
type Namesakes<'a> = HashMap<(&'a str, u16), BTreeSet<u32>>;

fn namesakes<'a>(names: &'a Namesakes<'a>, facts: &'a Facts) -> Option<&'a BTreeSet<u32>> {
    names.get(&(facts.key.as_str(), facts.year?)).filter(|ids| !ids.is_empty())
}

/// Films and series. `claims` holds each entry's facts and supplied ID; the
/// result has one match per claim, in the same order.
pub fn titles(kind: Kind, claims: &[(&Facts, Option<u32>)], reference: &Reference) -> Vec<Match> {
    let mut by_id: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut known_names: Namesakes = HashMap::new();
    for (i, (facts, id)) in claims.iter().enumerate() {
        if let Some(id) = id {
            by_id.entry(*id).or_default().push(i);
        }
        if let Some(year) = facts.year {
            known_names.entry((&facts.key, year)).or_default();
        }
    }
    for ((_, id), (known, keys)) in reference.by_id.iter().filter(|((k, _), _)| *k == kind) {
        for (key, year) in keys.iter().zip(std::iter::repeat(known.year)) {
            if let Some(ids) = year.and_then(|y| known_names.get_mut(&(key.as_str(), y))) {
                ids.insert(*id);
            }
        }
    }

    let mut trusted: Vec<Option<(u32, Option<Doubt>)>> = vec![None; claims.len()];
    for (id, members) in by_id.iter().filter(|(id, _)| !reference.missing.contains(&(kind, **id))) {
        // Compare with the metadata, or failing that with what most entries say.
        let (names, year): (Vec<&str>, Option<u16>) = match reference.by_id.get(&(kind, *id)) {
            Some((known, keys)) => (keys.iter().map(String::as_str).collect(), known.year),
            None => {
                let (key, year) =
                    most_common(members.iter().map(|&i| (claims[i].0.key.as_str(), claims[i].0.year))).unwrap();
                (vec![key], year)
            }
        };
        for &i in members {
            let facts = claims[i].0;
            let verdicts: Vec<_> = names.iter().map(|n| agree(&facts.key, facts.year, n, year)).collect();
            trusted[i] = if verdicts.contains(&Agreement::Yes) {
                Some((*id, None))
            } else if verdicts.contains(&Agreement::YearOnly) {
                Some((*id, Some(Doubt::OtherTitle)))
            } else {
                None
            };
            // An ID that is only close loses against the one title with
            // exactly this name and year.
            if let Some(ids) = namesakes(&known_names, facts).filter(|ids| ids.len() == 1 && !ids.contains(id)) {
                trusted[i] = trusted[i].and(ids.first()).map(|&other| (other, Some(Doubt::WrongId)));
            }
        }
    }

    // Entries left without an ID may be recognised by exact name and year, if
    // that points to a single title.
    let mut claimed_names: Namesakes = HashMap::new();
    for (i, (facts, _)) in claims.iter().enumerate() {
        if let (Some((id, None)), Some(year)) = (trusted[i], facts.year) {
            claimed_names.entry((&facts.key, year)).or_default().insert(id);
        }
    }
    claims
        .iter()
        .enumerate()
        .map(|(i, (facts, id))| {
            if let Some((id, doubt)) = trusted[i] {
                return Match { identity: Identity::Tmdb(kind, id), doubt };
            }
            let ids = namesakes(&known_names, facts).or_else(|| namesakes(&claimed_names, facts));
            let identity = match ids.and_then(|ids| Some((ids.first()?, ids.len()))) {
                Some((&id, 1)) => Identity::Tmdb(kind, id),
                _ => Identity::Name(kind, facts.key.clone(), facts.year),
            };
            Match { identity, doubt: id.map(|_| Doubt::WrongId) }
        })
        .collect()
}

/// Channels have no universal ID. The same name in the same market is the same
/// channel; guide links are too often wrong to merge different names.
pub fn channel(facts: &Facts) -> Match {
    Match { identity: Identity::Channel { market: facts.market.clone(), key: facts.key.clone() }, doubt: None }
}

/// Guide links to ignore: one guide cannot be right for "Live 3" and "Live 4".
pub fn misused_guides<'a>(channels: impl Iterator<Item = (&'a str, &'a Facts)>) -> HashSet<String> {
    let mut numbers: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for (guide, facts) in channels {
        let last = facts.key.rsplit(' ').next().unwrap_or("");
        if facts.event && last.chars().all(char::is_numeric) {
            numbers.entry(guide).or_default().insert(last);
        }
    }
    numbers.into_iter().filter(|(_, n)| n.len() > 1).map(|(g, _)| g.to_owned()).collect()
}

/// The name to show when the metadata service has none.
pub fn best_name<'a>(names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    most_common(names)
}
