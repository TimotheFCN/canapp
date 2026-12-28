//! What a source gives us, before any interpretation.

use crate::catalogue::rules::Hdr;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Movie,
    Series,
    Live,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Movie, Kind::Series, Kind::Live];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Movie => "movie",
            Kind::Series => "series",
            Kind::Live => "live",
        }
    }
}

/// One line of a source's catalogue. Stored unchanged, so that better rules can
/// be applied later without asking the source again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub kind: Kind,
    /// The source's own identifier, unique per source and kind.
    pub remote_id: String,
    pub name: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub tmdb: Option<u32>,
    #[serde(default)]
    pub guide: Option<String>,
    #[serde(default)]
    pub catchup_days: u16,
    #[serde(default)]
    pub image: Option<String>,
    /// When the source added it, in Unix seconds.
    #[serde(default)]
    pub added: Option<i64>,
    /// File type, part of a film's address.
    #[serde(default)]
    pub extension: Option<String>,
    #[serde(default)]
    pub technical: Option<Technical>,
    #[serde(default)]
    pub details: Option<Details>,
}

/// What a film or series is about.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(default)]
pub struct Details {
    pub plot: Option<String>,
    /// As written by the source, in any language.
    pub genres: Vec<String>,
    pub cast: Vec<String>,
    pub director: Option<String>,
    pub minutes: Option<u16>,
    /// From what age, in the country of the server's language.
    pub age: Option<u8>,
    /// A wide picture.
    pub backdrop: Option<String>,
}

impl Details {
    pub fn people(&self) -> impl Iterator<Item = &str> {
        self.director.iter().chain(&self.cast).map(String::as_str)
    }

    /// Fills what is missing with what `other` knows.
    pub fn complete_with(&mut self, other: &Details) {
        fn fill<T: Clone>(mine: &mut Option<T>, theirs: &Option<T>) {
            if mine.is_none() {
                mine.clone_from(theirs);
            }
        }
        fill(&mut self.plot, &other.plot);
        fill(&mut self.director, &other.director);
        fill(&mut self.minutes, &other.minutes);
        fill(&mut self.age, &other.age);
        fill(&mut self.backdrop, &other.backdrop);
        if self.genres.is_empty() {
            self.genres.clone_from(&other.genres);
        }
        if self.cast.is_empty() {
            self.cast.clone_from(&other.cast);
        }
    }
}

/// One episode of a series, as its source describes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    pub remote_id: String,
    pub season: u16,
    pub number: u16,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub plot: Option<String>,
    #[serde(default)]
    pub minutes: Option<u16>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub extension: Option<String>,
}

/// One line of a TV guide. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct Programme {
    /// The guide's identifier of the channel.
    pub guide: String,
    pub start: i64,
    pub stop: i64,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// What is in a file, as its source declares it or as it was when played.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Technical {
    pub width: Option<u32>,
    pub video_codec: Option<String>,
    pub hdr: Option<Hdr>,
    pub audio_codec: Option<String>,
    pub audio_channels: Option<u8>,
    pub kbps: Option<u32>,
    /// Those of the sound. Only known once it was played.
    pub languages: Vec<String>,
    /// Those of the subtitles that say everything, once the file was opened.
    pub subtitles: Option<Vec<String>>,
}
