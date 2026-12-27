//! The clock inside a TV channel.
//!
//! Every picture of a channel carries a time that counts up while the channel
//! runs, the same live and in what its source keeps. The addresses of a source
//! are far less exact: they count in minutes, live comes a minute or two later
//! than the same picture is kept, and when minutes are missing it sends the ones
//! after them without a word. So the clock says what is really shown.

use crate::store::now_exactly;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) const PACKET: usize = 188;
pub(crate) const SYNC: u8 = 0x47;
/// The clock has 33 bits, and ticks 90,000 times a second.
const ROUND: f64 = (1u64 << 33) as f64 / 90_000.0;
/// A channel that was started again counts from somewhere else.
const LEAP: f64 = 600.0;
const BACK: f64 = -10.0;
/// Radio has no picture.
const PICTURES_WITHIN: usize = 400_000;

/// Reads the clock of a stream while it passes.
#[derive(Default)]
pub struct Clock {
    rest: Vec<u8>,
    seen: usize,
    /// The part of the stream that is followed.
    track: Option<u16>,
    sound: Option<(u16, f64)>,
    /// The first time that was read.
    pub first: Option<f64>,
    last: Option<f64>,
    /// Live: the present minus the time of what arrives.
    received: Option<f64>,
}

impl Clock {
    /// Reads on. Says after how many of these bytes the clock leaps, if it does:
    /// what follows cannot be joined to what came before.
    pub fn read(&mut self, bytes: &[u8]) -> Option<usize> {
        let before = self.rest.len();
        self.rest.extend_from_slice(bytes);
        self.seen += bytes.len();
        let all = std::mem::take(&mut self.rest);
        let mut at = 0;
        while at + PACKET <= all.len() {
            let aligned = all[at] == SYNC && all.get(at + PACKET).is_none_or(|b| *b == SYNC);
            if !aligned {
                at += 1;
                continue;
            }
            if let Some((track, time, picture)) = time_of(&all[at..at + PACKET])
                && self.follows(track, time, picture)
            {
                let leaps = self.last.is_some_and(|last| !(BACK..LEAP).contains(&since(last, time)));
                let received = now_exactly() - time;
                if leaps {
                    self.received = None;
                }
                self.received = Some(self.received.map_or(received, |r| r.min(received)));
                self.last = Some(time);
                self.first.get_or_insert(time);
                if leaps {
                    return Some(at.saturating_sub(before));
                }
            }
            at += PACKET;
        }
        self.rest = all[at..].to_vec();
        None
    }

    /// The stream is read from its start again.
    pub fn rewind(&mut self) {
        self.rest.clear();
        self.last = None;
    }

    fn follows(&mut self, track: u16, time: f64, picture: bool) -> bool {
        if self.track.is_none() {
            if picture {
                self.track = Some(track);
            } else {
                self.sound.get_or_insert((track, time));
                if self.seen > PICTURES_WITHIN {
                    self.track = Some(track);
                }
            }
        }
        self.track == Some(track)
    }

    /// Whether there is nothing more to wait for: a second of it, because
    /// sources also keep scraps of nothing.
    pub fn is_known(&self) -> bool {
        self.first.zip(self.last).is_some_and(|(first, last)| since(first, last) >= 1.0)
            || self.seen > 2 * PICTURES_WITHIN
    }
}

/// From one time to the next, also when the clock went round.
pub(crate) fn since(last: f64, time: f64) -> f64 {
    let far = time - last;
    if far > ROUND / 2.0 {
        far - ROUND
    } else if far < -ROUND / 2.0 {
        far + ROUND
    } else {
        far
    }
}

pub(crate) fn track_of(packet: &[u8]) -> u16 {
    u16::from(packet[1] & 0x1F) << 8 | u16::from(packet[2])
}

/// The track of a packet, its time in seconds, and whether it is a picture. Most
/// packets have none.
pub(crate) fn time_of(packet: &[u8]) -> Option<(u16, f64, bool)> {
    let starts = packet[1] & 0x40 != 0;
    let (extra, content) = (packet[3] & 0x20 != 0, packet[3] & 0x10 != 0);
    if !starts || !content {
        return None;
    }
    let from = if extra { 5 + usize::from(packet[4]) } else { 4 };
    let p = packet.get(from..)?;
    if p.len() < 14 || p[..3] != [0, 0, 1] || p[7] & 0x80 == 0 {
        return None;
    }
    let picture = (0xE0..=0xEF).contains(&p[3]);
    let sound = (0xC0..=0xDF).contains(&p[3]) || p[3] == 0xBD;
    if !picture && !sound {
        return None;
    }
    let ticks = u64::from(p[9] >> 1 & 7) << 30
        | u64::from(p[10]) << 22
        | u64::from(p[11] >> 1) << 15
        | u64::from(p[12]) << 7
        | u64::from(p[13] >> 1);
    Some((track_of(packet), ticks as f64 / 90_000.0, picture))
}

/// Holes in what a source keeps can be this long.
const HOLE: f64 = 15.0 * 60.0;
/// Live is not later than that.
const LATEST: f64 = 5.0 * 60.0;
const SETTLES_WITHIN: Duration = Duration::from_secs(10);
/// Some sources count every file from zero: their clock says nothing.
const FROM_ZERO: f64 = 10.0;

/// What the clocks of the channels stand for.
#[derive(Default)]
pub struct Clocks {
    /// By version: the moments, in Unix seconds, at which its clock was zero. It
    /// starts again now and then, and does not drift in between.
    zeros: HashMap<i64, Vec<f64>>,
    live: HashMap<i64, Live>,
}

struct Live {
    clock: Arc<Mutex<Clock>>,
    since: Instant,
    /// What the connection before it came to.
    usual: Option<f64>,
}

impl Live {
    /// The present minus the time of what arrives. Sources first send what they
    /// have, so it takes some seconds to be true.
    fn received(&self) -> impl Iterator<Item = f64> + use<> {
        let usual = self.usual.filter(|_| self.since.elapsed() < SETTLES_WITHIN);
        self.clock.lock().unwrap().received.into_iter().chain(usual)
    }
}

impl Clocks {
    /// The moment at which a file starts that was asked from there, and whose
    /// first time is `first`. It never starts too early, but too late when the
    /// source has a hole: the earliest answer is the right one.
    pub fn start_of(&mut self, version: i64, asked: i64, first: Option<f64>) -> f64 {
        let asked = asked as f64;
        let Some(first) = first.filter(|f| *f > FROM_ZERO) else { return asked };
        let zero = asked - first;
        let zeros = self.zeros.entry(version).or_default();
        let known = zeros.iter_mut().find(|known| (**known - zero).abs() < HOLE);
        match known {
            Some(known) => {
                *known = known.max(zero);
                *known + first
            }
            None => {
                zeros.push(zero);
                asked
            }
        }
    }

    pub fn goes_live(&mut self, version: i64, clock: Arc<Mutex<Clock>>) {
        let usual = self.live.get(&version).and_then(|before| before.received().reduce(f64::min));
        self.live.insert(version, Live { clock, since: Instant::now(), usual });
    }

    /// How many seconds later than in its recordings a channel is received live.
    pub fn delay(&self, version: i64) -> Option<f64> {
        let live = self.live.get(&version)?;
        let zeros = self.zeros.get(&version)?;
        let delays = live.received().flat_map(|received| zeros.iter().map(move |zero| received - zero));
        delays.filter(|d| (-30.0..LATEST).contains(d)).map(|d| d.max(0.0)).min_by(f64::total_cmp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(seconds: f64, kind: u8) -> Vec<u8> {
        let t = (seconds * 90_000.0) as u64;
        let time =
            [0x21 | (t >> 29 & 0x0E) as u8, (t >> 22) as u8, (t >> 14) as u8 | 1, (t >> 7) as u8, (t << 1) as u8 | 1];
        let mut p = vec![SYNC, 0x41, kind, 0x10, 0, 0, 1, kind, 0, 0, 0x80, 0x80, 5];
        p.extend(time);
        p.resize(PACKET, 0xFF);
        p
    }

    #[test]
    fn a_clock_is_read_however_the_bytes_are_cut() {
        let stream: Vec<u8> = [packet(99.0, 0xC0), packet(100.0, 0xE0), packet(100.04, 0xE0)].concat();
        for size in [1, 7, 188, 200, 1000] {
            let mut clock = Clock::default();
            // Joined in the middle of a packet.
            assert!(clock.read(&[1, 2, 3]).is_none());
            assert!(stream.chunks(size).all(|part| clock.read(part).is_none()));
            assert_eq!(clock.first, Some(100.0), "the picture counts, by {size}");
        }
    }

    #[test]
    fn a_new_start_of_the_channel_is_noticed() {
        let mut clock = Clock::default();
        assert_eq!(clock.read(&packet(ROUND - 1.0, 0xE0)), None);
        assert_eq!(clock.read(&packet(1.0, 0xE0)), None, "the clock only went round");
        assert_eq!(clock.read(&packet(60.0, 0xE0)), None, "a hole");
        assert_eq!(clock.read(&[packet(61.0, 0xE0), packet(5.0, 0xE0)].concat()), Some(PACKET));
    }

    #[test]
    fn files_that_start_late_are_known_by_the_others() {
        let mut clocks = Clocks::default();
        assert_eq!(clocks.start_of(1, 10_000, Some(4_000.0)), 10_000.0);
        // Three minutes are missing.
        assert_eq!(clocks.start_of(1, 10_060, Some(4_240.0)), 10_240.0);
        // A first answer after a hole is corrected by a better one.
        assert_eq!(clocks.start_of(2, 20_000, Some(700.0)), 20_000.0);
        assert_eq!(clocks.start_of(2, 20_300, Some(800.0)), 20_300.0);
        assert_eq!(clocks.start_of(2, 20_000, Some(700.0)), 20_200.0);
        // Each file counts from zero.
        assert_eq!(clocks.start_of(3, 30_000, Some(1.4)), 30_000.0);
        assert_eq!(clocks.start_of(3, 30_600, Some(1.4)), 30_600.0);
        assert_eq!(clocks.start_of(3, 30_060, Some(1.4)), 30_060.0);
    }
}
