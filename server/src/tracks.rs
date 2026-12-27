//! What a person can choose in a film: one entry for each thing they would hear
//! or read. Files repeat the same track in several formats, leave broken ones,
//! and forget to say which subtitles are only for the foreign parts.

use crate::rules::Purpose;
use serde::Serialize;
use std::cmp::Reverse;
use utoipa::ToSchema;

#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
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
