//! FFmpeg and ffprobe: what is in a stream, and turning it into parts that
//! browsers understand. The picture is never converted, only the sound, so a
//! small computer is enough.

use crate::catalogue::entry::Technical;
use crate::catalogue::rules::{Hdr, Purpose, Rules};
use crate::catalogue::text;
use crate::playback::tracks::{Facts, Track, complete, tidy_audio, tidy_subtitles};
use crate::store::now;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct Media {
    pub video: usize,
    pub codec: String,
    pub audio: Vec<Track>,
    pub subtitles: Vec<Track>,
    pub duration: Option<u32>,
    pub technical: Technical,
}

#[derive(Clone, Copy)]
pub enum Start {
    Live,
    /// A channel at a past moment.
    Past(Cut),
    /// Seconds from the beginning.
    Film(i64),
}

impl Start {
    /// How much of the stream to study, if not as much as usual.
    fn look(self) -> Option<[&'static str; 4]> {
        match self {
            Start::Live => Some(LOOK_BRIEFLY),
            Start::Past(_) => Some(LOOK_AT_A_RECORDING),
            Start::Film(_) => None,
        }
    }
}

/// What to ask a source that kept a channel. Sources only count in minutes.
#[derive(Clone, Copy)]
pub struct Cut {
    /// When the file starts, in Unix seconds.
    pub file: i64,
}

impl Cut {
    /// The minute to ask for this moment, or the one before: a whole picture has
    /// to come first. Sources send the first third of a file at once, so near the
    /// present there is no time for that.
    pub fn at(moment: i64) -> Cut {
        let early = if now() - moment > 5 * 60 { WHOLE_PICTURE_WITHIN } else { 0 };
        Cut { file: (moment - early).div_euclid(60) * 60 }
    }

    /// The last moment that comes at once, up to the wished one. What comes later
    /// is sent little faster than it is watched.
    pub fn soon(file: f64, wished: f64) -> f64 {
        wished.min(file + (now() as f64 - file) / 4.0).max(file)
    }

    /// How much there is of it. A source asked for minutes to come sends nearly
    /// nothing.
    pub fn minutes(self) -> i64 {
        ((now() - self.file) / 60 + 1).min(REPLAY_MINUTES)
    }

    /// When the file ends. It grows until then.
    pub fn end(self) -> i64 {
        self.file + REPLAY_MINUTES * 60
    }
}

/// The player asks for more after that. Longer would fill the disk of someone
/// who fell asleep.
const REPLAY_MINUTES: i64 = 3 * 60;

pub const PLAYLIST: &str = "index.m3u8";
/// Written by FFmpeg: when they are in the film.
const FIRST_PICTURE: &str = "first-picture.txt";
const FIRST_SOUND: &str = "first-sound.txt";
pub const END: &str = "#EXT-X-ENDLIST";

/// The parts in a playlist: their number, and the length the film gives them.
pub fn parts(list: &str) -> impl Iterator<Item = (u32, f64)> {
    let mut length = 0.0;
    list.lines().filter_map(move |line| {
        if let Some(seconds) = line.strip_prefix("#EXTINF:") {
            length = seconds.trim_end_matches(',').parse().unwrap_or(0.0);
        }
        part_number(line).map(|number| (number, length))
    })
}

/// A playlist without the parts that are more than this many seconds after the one
/// that is watched, since they come in one go from a fast source. One more is shown
/// for each that is asked for: Apple's player gives up on a playlist that stays the
/// same.
pub fn until(list: &str, watched: u32, seconds: f64) -> &str {
    let mut ahead = 0.0;
    let last = parts(list).filter(|(number, _)| *number > watched).find(|(_, length)| {
        ahead += length;
        ahead >= seconds
    });
    let end = last.and_then(|(number, _)| {
        let name = format!("part-{number}.m4s\n");
        Some(list.find(&name)? + name.len())
    });
    end.map_or(list, |end| &list[..end])
}

pub fn part_number(name: &str) -> Option<u32> {
    name.strip_prefix("part-")?.strip_suffix(".m4s")?.parse().ok()
}

/// The tools otherwise study a channel for five seconds before starting.
const LOOK_BRIEFLY: [&str; 4] = ["-analyzeduration", "700000", "-probesize", "2000000"];
/// Unlike a channel, a recording comes faster than it is watched.
const LOOK_AT_A_RECORDING: [&str; 4] = ["-analyzeduration", "2000000", "-probesize", "8000000"];
const WHOLE_PICTURE_WITHIN: i64 = 12;
const SEGMENT_SECONDS: u32 = 2;
/// How far back a channel can be rewound.
const REWIND_SECONDS: u32 = 30 * 60;

/// Files name languages with three letters, in two standards.
fn language(code: &str) -> Option<String> {
    const CODES: &[(&str, &[&str])] = &[
        ("ar", &["ara"]),
        ("bg", &["bul"]),
        ("cs", &["cze", "ces"]),
        ("da", &["dan"]),
        ("de", &["ger", "deu"]),
        ("el", &["gre", "ell"]),
        ("en", &["eng"]),
        ("es", &["spa"]),
        ("et", &["est"]),
        ("fi", &["fin"]),
        ("fr", &["fre", "fra"]),
        ("he", &["heb"]),
        ("hi", &["hin"]),
        ("hr", &["hrv"]),
        ("hu", &["hun"]),
        ("id", &["ind"]),
        ("it", &["ita"]),
        ("ja", &["jpn"]),
        ("ko", &["kor"]),
        ("lt", &["lit"]),
        ("lv", &["lav"]),
        ("nl", &["dut", "nld"]),
        ("no", &["nor", "nob"]),
        ("pl", &["pol"]),
        ("pt", &["por"]),
        ("ro", &["rum", "ron"]),
        ("ru", &["rus"]),
        ("sk", &["slo", "slk"]),
        ("sl", &["slv"]),
        ("sq", &["alb", "sqi"]),
        ("sr", &["srp"]),
        ("sv", &["swe"]),
        ("th", &["tha"]),
        ("tr", &["tur"]),
        ("uk", &["ukr"]),
        ("vi", &["vie"]),
        ("zh", &["chi", "zho"]),
    ];
    let code = code.to_lowercase();
    CODES.iter().find(|(two, three)| *two == code || three.contains(&code.as_str())).map(|(two, _)| (*two).to_owned())
}

/// No whole picture came, so it could not be started.
#[derive(Debug)]
pub struct NoPicture;

impl std::fmt::Display for NoPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the stream ended before it started")
    }
}

impl std::error::Error for NoPicture {}

/// What a film or a channel is made of. The tools know other formats that only
/// name addresses, and would open them by themselves: with a source that only
/// reaches the internet, they could lead back inside.
const FILES: [&str; 2] = ["-format_whitelist", "mpegts,matroska,webm,mov,mp4,avi,mpeg,flv,asf,ogg"];

/// Asks ffprobe what a file contains. `public`: of a source that only reaches the
/// internet, here and below.
pub async fn look_at(address: &str, start: Start, patience: Duration, rules: &Rules, public: bool) -> Result<Media> {
    #[derive(Deserialize)]
    struct Report {
        streams: Vec<Found>,
        format: Option<Format>,
    }
    #[derive(Deserialize)]
    struct Format {
        duration: Option<String>,
        bit_rate: Option<String>,
    }
    #[derive(Deserialize)]
    struct Extra {
        #[serde(rename = "side_data_type")]
        name: Option<String>,
    }
    #[derive(Deserialize)]
    struct Found {
        index: usize,
        codec_type: String,
        codec_name: Option<String>,
        width: Option<u32>,
        color_transfer: Option<String>,
        #[serde(default)]
        side_data_list: Vec<Extra>,
        channels: Option<u8>,
        #[serde(default)]
        tags: HashMap<String, String>,
        #[serde(default)]
        disposition: HashMap<String, u8>,
    }
    let mut command = Command::new("ffprobe");
    command.args(["-v", "error", "-print_format", "json", "-show_streams", "-show_format"]);
    command.args(FILES.iter().filter(|_| public));
    if let Some(look) = start.look() {
        command.args(look).args(["-seekable", "0"]);
    }
    command.arg(address).stdin(Stdio::null()).kill_on_drop(true);
    let output = tokio::time::timeout(patience, command.output())
        .await
        .context("the source is too slow")?
        .context("starting ffprobe")?;
    let report: Report = serde_json::from_slice(&output.stdout).context("nothing to play there")?;
    // Counted by the program that made the file: "DURATION" or "DURATION-eng".
    let said = |f: &Found, fact: &str| {
        let of = |tag: &str| tag.strip_prefix(fact).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'));
        f.tags.iter().find(|(tag, _)| of(tag)).map(|(_, value)| value.clone())
    };
    // "01:46:26.234000000"
    let seconds = |clock: String| {
        let parts = clock.split(':').map(|part| part.parse::<f64>().ok());
        parts.reduce(|total, part| Some(total? * 60.0 + part?)).flatten().map(|s| s as u32)
    };
    let tracks = |kind: &str, codecs: &[&str]| -> Vec<Track> {
        let wanted = |f: &&Found| {
            f.codec_type == kind && (codecs.is_empty() || f.codec_name.as_deref().is_some_and(|c| codecs.contains(&c)))
        };
        let track = |f: &Found| {
            let name = f.tags.get("title").cloned();
            // "fr" or "fre", sometimes "fr-CA".
            let code = f.tags.get("language").map_or("", String::as_str);
            let (code, region) = code.split_once('-').unwrap_or((code, ""));
            let words = text::key(&format!("{region} {}", name.as_deref().unwrap_or_default()));
            let words: Vec<_> = words.split_whitespace().collect();
            let language = language(code).or_else(|| rules.spoken(&words).map(str::to_owned));
            let flagged = |flag: &str| f.disposition.get(flag) == Some(&1);
            let declared = [
                ("comment", Purpose::Commentary),
                ("visual_impaired", Purpose::Described),
                ("forced", Purpose::Forced),
                ("hearing_impaired", Purpose::Hearing),
            ];
            let declared = declared.into_iter().find(|(flag, _)| flagged(flag)).map(|(_, purpose)| purpose);
            Track {
                index: f.index,
                market: language.as_deref().and_then(|l| rules.accent(l, &words)).map(str::to_owned),
                purpose: declared
                    .or_else(|| rules.purpose(&words))
                    .filter(|p| kind == "subtitle" || !matches!(p, Purpose::Forced | Purpose::Hearing))
                    .unwrap_or_default(),
                language,
                name,
                codec: f.codec_name.clone(),
                facts: Facts {
                    channels: f.channels,
                    lines: said(f, "NUMBER_OF_FRAMES").and_then(|n| n.parse().ok()),
                    end: said(f, "DURATION").and_then(seconds),
                },
            }
        };
        report.streams.iter().filter(wanted).map(track).collect()
    };
    let picture = report.streams.iter().find_map(|f| match f.codec_name.as_deref() {
        // Cover pictures.
        Some("mjpeg" | "png" | "bmp" | "gif") => None,
        Some(codec) if f.codec_type == "video" => Some((f, codec.to_owned())),
        _ => None,
    });
    let Some((picture, codec)) = picture else { bail!("no picture in there") };
    // The size comes with the first whole one.
    if picture.width.is_none_or(|w| w == 0) && !matches!(start, Start::Film(_)) {
        return Err(NoPicture.into());
    }
    let duration = report.format.as_ref().and_then(|f| f.duration.as_ref()?.parse::<f64>().ok());
    let duration = duration.filter(|_| matches!(start, Start::Film(_))).map(|d| d as u32);
    let audio = tidy_audio(tracks("audio", &[]), duration);
    let dolby = picture.side_data_list.iter().any(|d| d.name.as_ref().is_some_and(|n| n.starts_with("DOVI")));
    // The sound with the most channels, as a person would describe the film.
    let sound =
        report.streams.iter().filter(|f| f.codec_type == "audio").max_by_key(|f| (f.channels, usize::MAX - f.index));
    // The others are images, which only a conversion of the picture shows.
    let subtitles = tidy_subtitles(tracks("subtitle", &["subrip", "ass", "ssa", "mov_text", "webvtt"]), duration);
    let technical = Technical {
        width: picture.width,
        video_codec: Some(codec.clone()),
        hdr: if dolby { Some(Hdr::DolbyVision) } else { picture.color_transfer.as_deref().and_then(Hdr::stored_as) },
        audio_codec: sound.and_then(|f| f.codec_name.clone()),
        audio_channels: sound.and_then(|f| f.channels),
        kbps: report.format.as_ref().and_then(|f| Some(f.bit_rate.as_ref()?.parse::<u32>().ok()? / 1000)),
        languages: complete(&audio),
        subtitles: Some(complete(&subtitles)),
    };
    Ok(Media { video: picture.index, codec, audio, technical, subtitles, duration })
}

pub fn repackage(
    address: &str,
    start: Start,
    media: &Media,
    audio: Option<usize>,
    folder: &Path,
    public: bool,
) -> Command {
    let mut c = Command::new("ffmpeg");
    // Joining a channel in the middle of a picture always gives errors.
    let tell = if let Start::Film(_) = start { "error" } else { "fatal" };
    c.args(["-nostdin", "-v", tell, "-fflags", "+genpts"]);
    // Sources hang up on films that are paused for long.
    c.args([
        "-reconnect",
        "1",
        "-reconnect_streamed",
        "1",
        "-reconnect_on_network_error",
        "1",
        "-reconnect_delay_max",
        "4",
    ]);
    // A picture starts at a key frame, often seconds before what is asked. Each
    // output would be moved to zero by its own first time, and the subtitles would
    // not match: they keep the times of the film instead.
    let film_times = ["-copyts", "-start_at_zero"];
    match start {
        Start::Live => c.args(["-reconnect_at_eof", "1"]),
        Start::Past(_) => c.args(film_times).args(["-seekable", "0"]),
        Start::Film(at) => c.args(film_times).args(["-noaccurate_seek", "-ss", &at.to_string()]),
    };
    c.args(start.look().into_iter().flatten());
    let live = matches!(start, Start::Live);
    c.args(FILES.iter().filter(|_| public));
    c.args(["-i", address, "-map", &format!("0:{}", media.video)]);
    if let Some(audio) = audio {
        c.args(["-map", &format!("0:{audio}"), "-c:a", "aac", "-b:a", "192k", "-ac", "2"]);
    }
    c.args(["-c:v", "copy"]);
    if media.codec == "hevc" {
        c.args(["-tag:v", "hvc1"]);
    }
    c.args(["-f", "hls", "-hls_segment_type", "fmp4", "-hls_time", &SEGMENT_SECONDS.to_string()]);
    c.arg("-hls_segment_filename").arg(folder.join("part-%d.m4s"));
    if live {
        c.args(["-hls_list_size", &(REWIND_SECONDS / SEGMENT_SECONDS).to_string()]);
        c.args(["-hls_flags", "delete_segments+independent_segments+temp_file+program_date_time"]);
    } else {
        c.args(["-hls_playlist_type", "event", "-hls_flags", "independent_segments+temp_file"]);
        // Browsers disagree about a picture that does not start at zero.
        c.args(["-avoid_negative_ts", "make_zero"]);
    }
    c.arg(folder.join(PLAYLIST));
    if !live {
        for (track, file) in [(Some(media.video), FIRST_PICTURE), (audio, FIRST_SOUND)] {
            let Some(track) = track else { continue };
            c.args(["-map", &format!("0:{track}"), "-c", "copy", "-frames", "1", "-flush_packets", "1"]);
            c.args(["-f", "framecrc"]).arg(folder.join(file));
        }
        for track in &media.subtitles {
            c.args(["-map", &format!("0:{}", track.index), "-c:s", "webvtt", "-flush_packets", "1"]);
            c.arg(folder.join(format!("subtitles-{}.vtt", track.index)));
        }
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).kill_on_drop(true);
    c
}

/// Every device plays these as they are.
const COMMON_SOUNDS: [&str; 3] = ["aac", "ac3", "eac3"];

/// A film in one file for a device to keep, with all that can be heard and read
/// in the order of `media`.
pub fn whole(file: &Path, media: &Media, to: &Path, public: bool) -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-v", "error", "-y", "-fflags", "+genpts"]);
    c.args(FILES.iter().filter(|_| public)).arg("-i").arg(file);
    c.args(["-map", &format!("0:{}", media.video), "-c:v", "copy"]);
    if media.codec == "hevc" {
        c.args(["-tag:v", "hvc1"]);
    }
    for (i, track) in media.audio.iter().enumerate() {
        c.args(["-map", &format!("0:{}", track.index)]);
        if track.codec.as_deref().is_some_and(|codec| COMMON_SOUNDS.contains(&codec)) {
            c.args([&format!("-c:a:{i}"), "copy"]);
        } else {
            c.args([&format!("-c:a:{i}"), "aac", &format!("-b:a:{i}"), "192k", &format!("-ac:a:{i}"), "2"]);
        }
    }
    for track in &media.subtitles {
        c.args(["-map", &format!("0:{}", track.index)]);
    }
    c.args(["-c:s", "mov_text", "-map_chapters", "-1"]);
    // The first subtitles can come long after the first picture.
    c.args(["-max_muxing_queue_size", "9999", "-f", "mp4"]).arg(to);
    c.stdin(Stdio::null()).stdout(Stdio::null()).kill_on_drop(true);
    c
}

/// The time in the film of the first packet of a track, as written by FFmpeg.
fn first_time(packets: &str) -> Option<f64> {
    // "#tb 0: 1/1000", then "0, decoded at, shown at, ...".
    let time = packets.lines().find(|l| !l.starts_with('#'))?.split(',').nth(1)?.trim();
    let (over, under) = packets.lines().find_map(|l| l.strip_prefix("#tb 0: "))?.split_once('/')?;
    Some(time.parse::<f64>().ok()? * over.parse::<f64>().ok()? / under.parse::<f64>().ok()?)
}

/// The times in the film of what the playlist starts with, one of which can come
/// before the other.
pub struct Beginning {
    pub playlist: f64,
    pub picture: f64,
}

pub async fn beginning(folder: &Path) -> Result<Beginning> {
    let first = |file: &str| first_time(&std::fs::read_to_string(folder.join(file)).unwrap_or_default());
    // Written before the first part, but by other threads of FFmpeg.
    let mut tries = 0;
    loop {
        match (first(FIRST_PICTURE), first(FIRST_SOUND)) {
            (Some(picture), Some(sound)) => return Ok(Beginning { playlist: picture.min(sound).max(0.0), picture }),
            // There may be no sound.
            (Some(picture), None) if tries > 5 => return Ok(Beginning { playlist: picture.max(0.0), picture }),
            _ if tries > 40 => bail!("the first picture has no time"),
            _ => tokio::time::sleep(Duration::from_millis(50)).await,
        }
        tries += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlist_grows_as_it_is_watched() {
        let part = |n| format!("#EXTINF:4.0,\npart-{n}.m4s\n");
        let list = format!("#EXTM3U\n{}{END}\n", (0..6).map(part).collect::<String>());
        let shown = |watched| {
            let list = until(&list, watched, 8.0);
            (parts(list).count(), list.contains(END))
        };
        assert_eq!([0, 1, 3].map(shown), [(3, false), (4, false), (6, false)]);
        assert_eq!(shown(4), (6, true));
    }
}
