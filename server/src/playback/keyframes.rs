//! Starts a channel at a whole picture.
//!
//! A channel is joined anywhere, but can only be shown from a whole picture,
//! which some send every ten seconds. The sound that comes before it would play
//! without a picture, or keep the player waiting. So what comes before the right
//! whole picture is left out, before the tools see it. So are the pictures sent
//! after it but shown before: they are made from those before it, and Apple's
//! decoder fails on them.

use crate::playback::clock::{PACKET, SYNC, since, time_of, track_of};
use axum::body::Bytes;

/// Radio: nothing to wait for.
const PICTURES_WITHIN: usize = 400_000;
/// Whole pictures that are not marked in a way we know.
const GIVE_UP_AFTER: usize = 30_000_000;
/// Longer than any picture is shown: something is missing.
const MISSING: f64 = 1.0;
const TABLES: u16 = 0;

/// The moment to start at, by the clock inside the channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wanted {
    pub time: f64,
    /// If that moment is missing: what is before it, instead of what follows.
    pub back: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// The time of the whole picture that comes first.
    pub picture: f64,
    /// The time to start watching at: there, or a little later.
    pub start: f64,
}

/// Leaves out what comes before the last whole picture that is not after the
/// wanted moment, or before the first one.
#[derive(Default)]
pub struct Beginning {
    wanted: Option<Wanted>,
    found: Option<Found>,
    over: bool,
    rest: Vec<u8>,
    /// What will be sent if nothing better comes.
    held: Vec<u8>,
    /// Say what is in the channel. Without them, nothing can be read.
    tables: Vec<u8>,
    list: Vec<u8>,
    listed_at: Option<u16>,
    seen: usize,
    pictures: bool,
    last: Option<f64>,
    /// The picture being received is shown before the whole one.
    earlier: bool,
    /// Where the pictures are.
    track: u16,
}

impl Beginning {
    pub fn at(wanted: Option<Wanted>) -> Beginning {
        Beginning { wanted, ..Beginning::default() }
    }

    /// For what starts elsewhere: everything goes through.
    pub fn passed() -> Beginning {
        Beginning { over: true, ..Beginning::default() }
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    pub fn found(&self) -> Option<Found> {
        self.found
    }

    /// Takes what was received, and gives what can be sent.
    pub fn pass(&mut self, bytes: Bytes) -> Bytes {
        if self.over {
            return bytes;
        }
        self.seen += bytes.len();
        self.rest.extend_from_slice(&bytes);
        let all = std::mem::take(&mut self.rest);
        let mut at = 0;
        while at + PACKET <= all.len() && !self.over {
            let aligned = all[at] == SYNC && all.get(at + PACKET).is_none_or(|b| *b == SYNC);
            if !aligned {
                at += 1;
                continue;
            }
            self.take(&all[at..at + PACKET]);
            at += PACKET;
        }
        self.rest = all[at..].to_vec();
        if self.seen > if self.pictures { GIVE_UP_AFTER } else { PICTURES_WITHIN } {
            self.over = true;
        }
        if self.over { self.finish() } else { Bytes::new() }
    }

    /// There is no more to choose from.
    pub fn finish(&mut self) -> Bytes {
        self.over = true;
        let mut held = std::mem::take(&mut self.held);
        held.append(&mut self.rest);
        held.into()
    }

    fn take(&mut self, packet: &[u8]) {
        self.read_tables(packet);
        if let Some((track, time, true)) = time_of(packet) {
            self.pictures = true;
            self.track = track;
            self.judge(time, is_whole(packet));
            self.earlier = self.found.is_some_and(|found| since(found.picture, time) < 0.0);
        }
        if !(self.earlier && self.track == track_of(packet)) {
            self.held.extend_from_slice(packet);
        }
    }

    fn judge(&mut self, time: f64, whole: bool) {
        let Some(wanted) = self.wanted else {
            match self.found {
                Some(found) => self.over = since(found.picture, time) > 0.0,
                None if whole => self.start_here(time, time),
                None => {}
            }
            return;
        };
        if since(wanted.time, time) <= 0.0 {
            self.last = Some(self.last.map_or(time, |last| if since(last, time) > 0.0 { time } else { last }));
            if whole {
                self.start_here(time, wanted.time);
            }
            return;
        }
        let missing = self.last.is_none_or(|last| since(last, time) > MISSING);
        match &mut self.found {
            Some(_) if !missing => self.over = true,
            Some(found) if wanted.back => {
                found.start = found.picture;
                self.over = true;
            }
            // Nothing before it could be shown: the next one, whenever it comes.
            _ => {
                self.found = None;
                self.wanted = None;
                self.judge(time, whole);
            }
        }
    }

    fn start_here(&mut self, picture: f64, start: f64) {
        self.found = Some(Found { picture, start });
        self.held.clear();
        self.held.extend_from_slice(&self.tables);
        self.held.extend_from_slice(&self.list);
    }

    fn read_tables(&mut self, packet: &[u8]) {
        let track = track_of(packet);
        let starts = packet[1] & 0x40 != 0;
        let kept = match track {
            TABLES => &mut self.tables,
            _ if self.listed_at == Some(track) => &mut self.list,
            _ => return,
        };
        if starts {
            kept.clear();
        }
        kept.extend_from_slice(packet);
        if track == TABLES && starts {
            self.listed_at = where_listed(packet).or(self.listed_at);
        }
    }
}

/// Where the list of the tracks of the first programme is.
fn where_listed(packet: &[u8]) -> Option<u16> {
    let from = if packet[3] & 0x20 != 0 { 5 + usize::from(packet[4]) } else { 4 };
    let table = packet.get(from + 1 + usize::from(*packet.get(from)?)..)?;
    let programmes = table.get(8..)?.as_chunks::<4>().0.iter();
    let length = usize::from(table[1] & 0x0F) << 8 | usize::from(table[2]);
    // Five bytes before the programmes, and four after them.
    programmes
        .take(length.checked_sub(9)? / 4)
        .find(|p| (p[0], p[1]) != (0, 0))
        .map(|p| u16::from(p[2] & 0x1F) << 8 | u16::from(p[3]))
}

/// Whether the picture that starts in this packet needs no other one.
fn is_whole(packet: &[u8]) -> bool {
    let extra = packet[3] & 0x20 != 0;
    if extra && packet[4] > 0 && packet[5] & 0x40 != 0 {
        return true;
    }
    let from = if extra { 5 + usize::from(packet[4]) } else { 4 };
    let Some(content) = packet.get(from + 9..) else { return false };
    content.windows(5).any(|w| {
        w[..3] == [0, 0, 1]
            && (
                // H.264, then HEVC, then MPEG-2: what comes before a whole one.
                w[3] & 0x80 == 0 && matches!(w[3] & 0x1F, 5 | 7)
                    || matches!(w[3], 0x40 | 0x42) && w[4] == 1
                    || w[3] == 0xB3
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture or a sound at this second, marked with what it is.
    fn packet(seconds: f64, kind: u8, whole: bool) -> Vec<u8> {
        let t = (seconds * 90_000.0) as u64;
        let mut p = vec![SYNC, 0x41, kind, 0x10, 0, 0, 1, kind, 0, 0, 0x80, 0x80, 5];
        let time = [t >> 29 & 0x0E | 0x21, t >> 22 & 0xFF, t >> 14 & 0xFF | 1, t >> 7 & 0xFF, t << 1 & 0xFF | 1];
        p.extend(time.map(|b| b as u8));
        p.extend([0, 0, 0, 1, if whole { 0x67 } else { 0x41 }, 0]);
        p.resize(PACKET, 0xFF);
        p
    }

    fn tables() -> Vec<u8> {
        let mut p = vec![SYNC, 0x40, 0, 0x10, 0, 0, 0xB0, 13, 0, 1, 0xC1, 0, 0, 0, 1, 0xF0, 0, 0, 0, 0, 0];
        p.resize(PACKET, 0xFF);
        let mut list = vec![SYNC, 0x50, 0, 0x10, 0, 2];
        list.resize(PACKET, 0xFF);
        [p, list].concat()
    }

    /// Four pictures a second and as much sound, whole ones every ten seconds
    /// from the third.
    fn channel(seconds: impl Iterator<Item = usize>) -> Vec<u8> {
        let packets = seconds.flat_map(|s| (0..4).map(move |q| s * 4 + q)).flat_map(|q| {
            let time = 1000.0 + q as f64 / 4.0;
            [packet(time, 0xE0, q % 40 == 12), packet(time, 0xC0, false)].concat()
        });
        tables().into_iter().chain(packets).collect()
    }

    fn cut(stream: &[u8], wanted: Option<(f64, bool)>) -> (Option<Found>, Vec<u8>) {
        let cut = |size: usize| {
            let mut beginning = Beginning::at(wanted.map(|(time, back)| Wanted { time, back }));
            let mut sent: Vec<u8> =
                stream.chunks(size).flat_map(|part| beginning.pass(Bytes::copy_from_slice(part))).collect();
            if !beginning.is_over() {
                sent.extend(beginning.finish());
            }
            (beginning.found(), sent)
        };
        let whole = cut(stream.len());
        assert_eq!(whole, cut(1000), "however it is received");
        whole
    }

    #[test]
    fn nothing_comes_before_the_first_whole_picture() {
        let stream = channel(0..30);
        let (found, sent) = cut(&stream, None);
        assert_eq!(found, Some(Found { picture: 1003.0, start: 1003.0 }));
        assert_eq!(sent[..2 * PACKET], tables());
        assert_eq!(sent[2 * PACKET..3 * PACKET], packet(1003.0, 0xE0, true));
        assert_eq!(sent[2 * PACKET..], stream[(2 + 3 * 8) * PACKET..]);
    }

    #[test]
    fn a_moment_starts_from_the_whole_picture_before_it() {
        let stream = channel(0..30);
        let at = |time: f64| cut(&stream, Some((time, false))).0.unwrap();
        assert_eq!(at(1019.5), Found { picture: 1013.0, start: 1019.5 });
        assert_eq!(at(1013.0), Found { picture: 1013.0, start: 1013.0 });
        assert_eq!(at(1001.0), Found { picture: 1003.0, start: 1003.0 }, "there is none before");
    }

    #[test]
    fn what_is_missing_is_left_to_the_side_people_go_to() {
        // From 1015 to 1040.
        let stream = channel((0..15).chain(40..60));
        let at = |back: bool| cut(&stream, Some((1020.0, back))).0.unwrap();
        assert_eq!(at(true), Found { picture: 1013.0, start: 1013.0 });
        assert_eq!(at(false), Found { picture: 1043.0, start: 1043.0 });
    }

    #[test]
    fn pictures_that_need_what_was_left_out_are_left_out() {
        let [whole, before, sound, after] = [
            packet(1010.0, 0xE0, true),
            packet(1009.9, 0xE0, false),
            packet(1009.9, 0xC0, false),
            packet(1010.1, 0xE0, false),
        ];
        let sent_for = |wanted| {
            let parts = [&packet(1009.0, 0xE0, false), &whole, &before, &sound, &after, &before, &after];
            let stream: Vec<u8> = tables().into_iter().chain(parts.into_iter().flatten().copied()).collect();
            cut(&stream, wanted).1[2 * PACKET..].to_vec()
        };
        // What is shown before it later needs nothing from before.
        let kept = [&whole[..], &sound, &after, &before, &after].concat();
        assert_eq!(sent_for(None), kept);
        assert_eq!(sent_for(Some((1010.0, false))), kept);
    }

    #[test]
    fn radio_goes_through() {
        let sound: Vec<u8> = (0..4000).flat_map(|q| packet(1000.0 + f64::from(q) / 4.0, 0xC0, false)).collect();
        let (found, sent) = cut(&sound, None);
        assert!(found.is_none() && sent == sound);
    }
}
