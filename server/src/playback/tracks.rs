//! What a person can choose in a film: one entry for each thing they would hear
//! or read. Files repeat the same track in several formats, leave broken ones,
//! and forget to say which subtitles are only for the foreign parts.

use crate::catalogue::rules::Purpose;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use utoipa::ToSchema;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Track {
    /// Its number in the file.
    pub index: usize,
    /// Two letters if known, such as "fr".
    pub language: Option<String>,
    /// The market it is made for, if the file says: Canadian French is "ca".
    pub market: Option<String>,
    pub purpose: Purpose,
    /// As written in the file, often technical.
    pub name: Option<String>,
    #[serde(skip)]
    pub codec: Option<String>,
    #[serde(skip)]
    pub facts: Facts,
}

/// What a file says about a track, if it does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Facts {
    pub channels: Option<u8>,
    /// Of subtitles.
    pub lines: Option<u32>,
    /// When it ends, in seconds.
    pub end: Option<u32>,
}

/// A track that ends before this share of the film is damaged, or of a part.
const WHOLE: f64 = 0.6;
/// With fewer lines, the longest subtitles say nothing about the others.
const MANY_LINES: u32 = 200;

impl Track {
    fn is_whole(&self, duration: Option<u32>) -> bool {
        match (self.facts.end, duration) {
            (Some(end), Some(film)) => f64::from(end) >= f64::from(film) * WHOLE,
            _ => true,
        }
    }

    /// How much is said, compared with the longest subtitles of the film. Lines
    /// are counted until the last one: those of a damaged track are still close
    /// together, those for the foreign parts are not.
    fn share(&self, longest: Facts) -> Option<f64> {
        let (lines, all) = (f64::from(self.facts.lines?), f64::from(longest.lines?));
        if lines < all / 20.0 {
            return Some(0.0);
        }
        Some(lines / f64::from(self.facts.end?.max(1)) / (all / f64::from(longest.end?.max(1))))
    }

    /// Whether a person would call both by the same name.
    fn is_like(&self, other: &Track) -> bool {
        self.language.is_some()
            && (&self.language, &self.market, self.purpose) == (&other.language, &other.market, other.purpose)
            // Each says something else.
            && self.purpose != Purpose::Commentary
    }
}

/// Keeps the first of those that are alike. The result is in the order of the file.
fn without_repeats(tracks: Vec<Track>) -> Vec<Track> {
    let mut kept: Vec<Track> = Vec::new();
    for track in tracks {
        if !kept.iter().any(|k| k.is_like(&track)) {
            kept.push(track);
        }
    }
    kept.sort_by_key(|t| t.index);
    kept
}

pub fn tidy_audio(mut tracks: Vec<Track>, duration: Option<u32>) -> Vec<Track> {
    tracks.sort_by_key(|t| (!t.is_whole(duration), Reverse(t.facts.channels), t.index));
    without_repeats(tracks)
}

pub fn tidy_subtitles(mut tracks: Vec<Track>, duration: Option<u32>) -> Vec<Track> {
    // Those of a commentary are of no use with the film's own sound.
    tracks.retain(|t| t.facts.lines != Some(0) && t.purpose != Purpose::Commentary);
    let longest = tracks.iter().map(|t| t.facts).filter(|f| f.lines >= Some(MANY_LINES)).max_by_key(|f| f.lines);
    for track in &mut tracks {
        // How much is said counts more than the name.
        match (track.purpose, longest.and_then(|longest| track.share(longest))) {
            (Purpose::Everything, Some(..0.25)) => track.purpose = Purpose::Forced,
            (Purpose::Forced, Some(0.75..)) => track.purpose = Purpose::Everything,
            _ => {}
        }
    }
    tracks.sort_by_key(|t| {
        let whole = t.purpose == Purpose::Forced || t.is_whole(duration);
        (!whole, t.market.is_none(), t.index)
    });
    // "French" next to "French (France)" is the same again.
    let precise: Vec<_> =
        tracks.iter().filter(|t| t.market.is_some()).map(|t| (t.language.clone(), t.purpose)).collect();
    tracks
        .retain(|t| t.market.is_some() || t.language.is_none() || !precise.contains(&(t.language.clone(), t.purpose)));
    without_repeats(tracks)
}

/// The languages in which everything is said.
pub fn complete(tracks: &[Track]) -> Vec<String> {
    let mut languages: Vec<String> = Vec::new();
    for track in tracks.iter().filter(|t| t.purpose == Purpose::Everything) {
        languages.extend(track.language.clone().filter(|l| !languages.contains(l)));
    }
    languages
}

/// Whose film it is: what they understand and prefer.
#[derive(Debug, Clone, Copy)]
pub struct Listener<'a> {
    pub language: &'a str,
    pub market: &'a str,
    /// Prefers the original sound with subtitles.
    pub original: bool,
    /// The language the film was made in, if anyone knows.
    pub spoken: Option<&'a str>,
}

impl Listener<'_> {
    /// The best of `tracks` made for one of these purposes, the first being
    /// preferred, then the person's own country.
    fn best<'t>(&self, tracks: impl Iterator<Item = &'t Track>, purposes: &[Purpose]) -> Option<usize> {
        let foreign = |t: &Track| match &t.market {
            Some(m) if m == self.market => 0,
            Some(m) if t.language.as_ref() != Some(m) => 2,
            _ => 1,
        };
        let rank = |t: &'t Track| Some(((purposes.iter().position(|p| *p == t.purpose)?, foreign(t)), t.index));
        tracks.filter_map(rank).min().map(|(_, index)| index)
    }

    /// What to hear, `asked` being a language that was chosen before. The order
    /// of the file means nothing: the first track is often the one of the country
    /// where it was made.
    pub fn sound(&self, tracks: &[Track], asked: Option<&str>) -> Option<usize> {
        const USUAL: &[Purpose] = &[Purpose::Everything, Purpose::Described];
        let own = Some(self.language);
        let first = if self.original { self.spoken.or_else(|| self.likely_original(tracks)) } else { own };
        // A track that does not say its language is most likely the usual one of
        // this file. After that, what most people understand.
        let order = asked.into_iter().map(Some).chain([first, None, own, self.spoken, Some("en")]);
        let of = |language: Option<&str>| self.best(tracks.iter().filter(|t| t.language.as_deref() == language), USUAL);
        order
            .into_iter()
            .find_map(of)
            .or_else(|| self.best(tracks.iter(), USUAL))
            .or_else(|| tracks.first().map(|t| t.index))
    }

    /// English among several languages, or the only one that is not the person's.
    fn likely_original<'t>(&self, tracks: &'t [Track]) -> Option<&'t str> {
        let others: BTreeSet<&str> =
            tracks.iter().filter_map(|t| t.language.as_deref()).filter(|l| *l != self.language).collect();
        others.get("en").or(others.first().filter(|_| others.len() == 1)).copied()
    }

    /// Everything that is said if the sound is in another language, otherwise
    /// only the foreign parts.
    pub fn subtitles(&self, tracks: &[Track], sound: Option<&Track>) -> Option<usize> {
        let purposes: &[Purpose] = match sound.and_then(|t| t.language.as_deref()) {
            Some(language) if language == self.language => &[Purpose::Forced],
            // Unknown: most likely what the person asked for.
            None if !self.original => return None,
            _ => &[Purpose::Everything, Purpose::Hearing, Purpose::Forced],
        };
        self.best(tracks.iter().filter(|t| t.language.as_deref() == Some(self.language)), purposes)
    }
}
