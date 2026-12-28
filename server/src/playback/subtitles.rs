//! Subtitles inside the stream. The apps can read a whole file of them, but only
//! what is in the stream follows it into a small window over other apps, or to
//! another screen. Players take them in parts, as long as those of the picture.

use crate::playback::ffmpeg::{PLAYLIST, part_number, parts};
use crate::playback::tracks::Track;
use std::fmt::Write;

/// Names the picture and its subtitles. Without subtitles, the playlist of the
/// picture says as much and comes sooner.
const EVERYTHING: &str = "main.m3u8";
/// Players must be told a rate, even with nothing to choose from.
const BITS_PER_SECOND: u32 = 8_000_000;

pub enum File {
    Everything,
    Playlist { track: usize },
    Part { track: usize, number: u32 },
}

impl File {
    pub fn named(name: &str) -> Option<File> {
        if name == EVERYTHING {
            return Some(File::Everything);
        }
        let (track, kind) = name.strip_prefix("subtitles-")?.split_once('.')?;
        match (track.split_once('-'), kind) {
            (None, "m3u8") => Some(File::Playlist { track: track.parse().ok()? }),
            (Some((track, number)), "vtt") => {
                Some(File::Part { track: track.parse().ok()?, number: number.parse().ok()? })
            }
            _ => None,
        }
    }
}

/// Each is named by its number: the apps know what to call it.
pub fn everything(tracks: &[Track]) -> String {
    let mut list = String::from("#EXTM3U\n");
    for track in tracks {
        let index = track.index;
        let _ = write!(list, "#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"subtitles\",NAME=\"{index}\"");
        if let Some(language) = &track.language {
            let _ = write!(list, ",LANGUAGE=\"{language}\"");
        }
        let _ = writeln!(list, ",AUTOSELECT=NO,DEFAULT=NO,URI=\"subtitles-{index}.m3u8\"");
    }
    let subtitles = if tracks.is_empty() { "" } else { ",SUBTITLES=\"subtitles\"" };
    let _ = writeln!(list, "#EXT-X-STREAM-INF:BANDWIDTH={BITS_PER_SECOND}{subtitles}\n{PLAYLIST}");
    list
}

/// As the picture's, part by part.
pub fn playlist(track: usize, picture: &str) -> String {
    let lines = picture.lines().filter(|line| !line.starts_with("#EXT-X-MAP"));
    let lines = lines.map(|line| match part_number(line) {
        Some(number) => format!("subtitles-{track}-{number}.vtt\n"),
        None => format!("{line}\n"),
    });
    lines.collect()
}

/// What is read during a part of the picture. `at`: the moment of the film at
/// which the playlist starts.
pub fn part(file: &str, picture: &str, number: u32, at: f64) -> String {
    let (mut start, mut length) = (at, 0.0);
    for (n, l) in parts(picture) {
        if n >= number {
            length = l;
            break;
        }
        start += l;
    }
    // Players count from the start of the playlist.
    let mut text = format!("WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:0,LOCAL:{}\n", clock(at));
    for cue in file.split("\n\n") {
        let times = cue.lines().find_map(|line| line.split_once(" --> "));
        let Some((from, to)) = times.and_then(|(from, to)| Some((seconds(from)?, seconds(to)?))) else { continue };
        if from < start + length && to > start {
            let _ = write!(text, "\n{}\n", cue.trim_matches('\n'));
        }
    }
    text
}

/// "01:02:03.456", or "02:03.456" with settings behind it.
fn seconds(clock: &str) -> Option<f64> {
    clock.split_whitespace().next()?.split(':').try_fold(0.0, |all, part| Some(all * 60.0 + part.parse::<f64>().ok()?))
}

fn clock(seconds: f64) -> String {
    let ms = (seconds * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: &str = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4.0,\npart-0.m4s\n#EXTINF:6.0,\npart-1.m4s\n";

    #[test]
    fn each_part_has_what_is_read_meanwhile() {
        let file = "WEBVTT\n\n00:59.000 --> 01:03.000\nbefore and in the first\n\n\
                    01:03.500 --> 01:04.500\nin both\n\n1\n01:00:00.000 --> 01:00:01.000\nmuch later\n\n01:05";
        let read = |number| {
            let text = part(file, PICTURE, number, 60.0);
            assert!(text.starts_with("WEBVTT\nX-TIMESTAMP-MAP=MPEGTS:0,LOCAL:00:01:00.000\n"), "{text}");
            ["first", "both", "later"].map(|word| text.contains(word))
        };
        assert_eq!(read(0), [true, true, false]);
        assert_eq!(read(1), [false, true, false]);
    }

    #[test]
    fn its_playlist_follows_the_picture() {
        let list = playlist(3, PICTURE);
        assert_eq!(list, "#EXTM3U\n#EXTINF:4.0,\nsubtitles-3-0.vtt\n#EXTINF:6.0,\nsubtitles-3-1.vtt\n");
    }
}
