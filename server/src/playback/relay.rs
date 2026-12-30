//! The only way from the video tools (FFmpeg) to a source.
//!
//! Sources count connections, and the tools open a new one before closing the
//! old one when they jump inside a film. The relay closes first, so a stream
//! never uses more than one connection. It also keeps logins out of the tools.
//!
//! Every new connection to a source takes most of a second. To start a film the
//! tools read its first bytes and the index at its end several times, so the
//! relay remembers them.

use crate::playback::clock::Clock;
use crate::playback::keyframes::{Beginning, Found, Wanted};
use crate::sources::reach::Clients;
use crate::store::now;
use anyhow::{Context, Result};
use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio_util::sync::CancellationToken;

/// What a source sends.
#[derive(Clone, Copy, PartialEq)]
pub enum Sent {
    /// Endless.
    Channel,
    Film,
    /// What a source kept of a channel. Each answer ends where it had arrived;
    /// there is more until then, in Unix seconds.
    Recording {
        until: i64,
    },
}

/// Where to ask, which can change with time for the same bytes.
pub type Address = Arc<dyn Fn() -> String + Send + Sync>;

/// Says whether enough was received for now.
pub type Enough = Box<dyn Fn() -> bool + Send + Sync>;

struct Line {
    address: Address,
    /// It only reaches the internet.
    public: bool,
    sent: Sent,
    enough: Enough,
    /// Whether the source refuses to go on.
    lost: Arc<AtomicBool>,
    /// The moment of a channel to start at, instead of its first whole picture.
    wanted: Mutex<Option<Wanted>>,
    /// The clock of a channel, read while it passes.
    clock: Arc<Mutex<Clock>>,
    /// A connection that was only looked at, for the first who asks.
    opened: Mutex<Option<Opened>>,
    /// Only for films: the others are read once, from start to end.
    memory: Option<Arc<Memory>>,
    /// One permit: the connection to the source.
    connection: Arc<Semaphore>,
    current: Mutex<CancellationToken>,
}

struct Opened {
    answer: reqwest::Response,
    permit: OwnedSemaphorePermit,
    /// What was read of it, not counting what was left out.
    parts: Vec<Bytes>,
    read: u64,
    beginning: Beginning,
    /// Another clock counts from there.
    leaps: bool,
}

/// Something that a source kept.
pub struct Kept {
    /// The first time of its clock.
    pub first: Option<f64>,
}

impl Line {
    fn beginning(&self, at: u64) -> Beginning {
        if self.sent == Sent::Film || at > 0 {
            Beginning::passed()
        } else {
            Beginning::at(*self.wanted.lock().unwrap())
        }
    }

    fn is_recording(&self) -> bool {
        matches!(self.sent, Sent::Recording { .. })
    }

    /// Asks the present connection to close and returns the next one's token.
    fn take_over(&self) -> CancellationToken {
        let next = CancellationToken::new();
        std::mem::replace(&mut *self.current.lock().unwrap(), next.clone()).cancel();
        next
    }
}

/// What was received of a film, as far as it is likely to be read again.
#[derive(Default)]
struct Memory(Mutex<Remembered>);

#[derive(Default)]
struct Remembered {
    /// Size and type of the film. Unknown until the source has shown that it can
    /// start anywhere.
    film: Option<(u64, Option<HeaderValue>)>,
    /// By position, without overlaps.
    parts: BTreeMap<u64, Bytes>,
    size: usize,
}

const KEPT_PER_CONNECTION: u64 = 6 << 20;
const KEPT_PER_FILM: usize = 14 << 20;
const FILMS_KEPT: usize = 3;

impl Memory {
    fn learn(&self, answer: &reqwest::Response) {
        let headers = answer.headers();
        let size = headers.get(header::CONTENT_RANGE).and_then(|v| v.to_str().ok()?.rsplit_once('/')?.1.parse().ok());
        let mut memory = self.0.lock().unwrap();
        if let (StatusCode::PARTIAL_CONTENT, Some(size)) = (answer.status(), size) {
            // Another size is another film: what was kept is of no use.
            if memory.film.as_ref().is_some_and(|(known, _)| *known != size) {
                *memory = Remembered::default();
            }
            memory.film = Some((size, headers.get(header::CONTENT_TYPE).cloned()));
        }
    }

    fn keep(&self, at: u64, part: &Bytes) {
        let mut memory = self.0.lock().unwrap();
        let before = memory.parts.range(..=at).next_back().map_or(0, |(start, p)| start + p.len() as u64);
        let after = memory.parts.range(at + 1..).next().map_or(u64::MAX, |(start, _)| *start);
        let end = (at + part.len() as u64).min(after);
        let from = before.max(at);
        if memory.film.is_none() || from >= end || memory.size >= KEPT_PER_FILM {
            return;
        }
        // A copy, because a slice would keep the whole network buffer.
        let new = Bytes::copy_from_slice(&part[(from - at) as usize..(end - at) as usize]);
        memory.size += new.len();
        memory.parts.insert(from, new);
    }

    /// Everything known from there on without a gap, and the film's size and type.
    fn from(&self, at: u64) -> Option<(Vec<Bytes>, u64, Option<HeaderValue>)> {
        let memory = self.0.lock().unwrap();
        let (size, kind) = memory.film.clone()?;
        let (mut next, mut found) = (at, Vec::new());
        while let Some((start, part)) = memory.parts.range(..=next).next_back() {
            let skip = (next - start) as usize;
            if skip >= part.len() {
                break;
            }
            found.push(part.slice(skip..));
            next = start + part.len() as u64;
        }
        (!found.is_empty()).then_some((found, size, kind))
    }
}

type Films = Arc<Mutex<VecDeque<(String, Arc<Memory>)>>>;
type Lines = Arc<Mutex<HashMap<String, Arc<Line>>>>;

pub struct Relay {
    address: String,
    shared: Shared,
    films: Films,
}

/// Sources need a moment to notice that a connection was closed. Asking again
/// too early counts as one too many.
pub const SETTLE: Duration = Duration::from_millis(150);
const WAITS: [Duration; 4] =
    [Duration::ZERO, Duration::from_millis(400), Duration::from_secs(1), Duration::from_secs(2)];
/// Recordings are written every few seconds.
const GROWS_EVERY: Duration = Duration::from_secs(5);
/// Fruitless attempts in a row, after which a recording is over.
const SILENT_AFTER: usize = 8;
/// Refusals in a row, after a second and a half.
const LOST_AFTER: usize = 3;

#[derive(Clone)]
struct Shared {
    lines: Lines,
    http: Clients,
}

/// Opens the only connection of the line, once the previous one is closed.
async fn connect(
    shared: &Shared,
    line: &Line,
    range: Option<HeaderValue>,
    cancelled: &CancellationToken,
) -> Result<(reqwest::Response, OwnedSemaphorePermit), StatusCode> {
    let permit = line.connection.clone().acquire_owned().await.expect("never closed");
    for (refusals, wait) in WAITS.into_iter().enumerate() {
        // Sources can also refuse because they have not noticed yet that the
        // previous connection is closed.
        if refusals == LOST_AFTER {
            line.lost.store(true, Ordering::Relaxed);
        }
        tokio::time::sleep(wait).await;
        let mut request = shared.http.of(line.public).get((line.address)());
        if let Some(range) = &range {
            request = request.header(header::RANGE, range);
        }
        let sent = tokio::select! {
            sent = request.send() => sent,
            () = cancelled.cancelled() => return Err(StatusCode::GONE),
        };
        match sent {
            Ok(r) if r.status().is_success() => {
                line.lost.store(false, Ordering::Relaxed);
                return Ok((r, permit));
            }
            // Said twice, it is true.
            Ok(r) if r.status() == StatusCode::NOT_FOUND && refusals > 0 && line.is_recording() => {
                return Err(StatusCode::NOT_FOUND);
            }
            Ok(r) => eprintln!("the source answered {}", r.status()),
            Err(e) => eprintln!("the source did not answer: {}", e.without_url()),
        }
    }
    Err(StatusCode::BAD_GATEWAY)
}

/// The rest of a recording from this byte on, once there is some. Nothing if it
/// is over.
async fn go_on(
    shared: &Shared,
    line: &Line,
    at: u64,
    until: i64,
    cancelled: &CancellationToken,
    send: &mpsc::Sender<std::io::Result<Bytes>>,
) -> Option<(reqwest::Response, OwnedSemaphorePermit)> {
    let range: HeaderValue = format!("bytes={at}-").parse().expect("only digits");
    let mut silent = 0;
    loop {
        // Asked before the wait: the last minute may be written during it.
        let over = now() > until;
        tokio::select! {
            () = tokio::time::sleep(GROWS_EVERY) => {}
            () = cancelled.cancelled() => return None,
            () = send.closed() => return None,
        }
        let permit = line.connection.clone().acquire_owned().await.expect("never closed");
        let request = shared.http.of(line.public).get((line.address)()).header(header::RANGE, range.clone()).send();
        let answer = tokio::select! {
            answer = request => answer,
            () = cancelled.cancelled() => return None,
        };
        match answer {
            Ok(r) if r.status() == StatusCode::PARTIAL_CONTENT && r.content_length() != Some(0) => {
                line.lost.store(false, Ordering::Relaxed);
                return Some((r, permit));
            }
            // Nothing new, or a source that only sends everything again.
            Ok(r) if over || r.status() == StatusCode::OK => return None,
            Ok(r) if [StatusCode::PARTIAL_CONTENT, StatusCode::RANGE_NOT_SATISFIABLE].contains(&r.status()) => {}
            Ok(r) => eprintln!("the source answered {}", r.status()),
            Err(e) => eprintln!("the source did not answer: {}", e.without_url()),
        }
        silent += 1;
        if silent == SILENT_AFTER {
            line.lost.store(true, Ordering::Relaxed);
            return None;
        }
        tokio::time::sleep(SETTLE).await;
        drop(permit);
    }
}

/// Where the tools want to start. They always read on from there.
fn start_of(range: Option<&HeaderValue>) -> Option<u64> {
    match range {
        None => Some(0),
        Some(range) => range.to_str().ok()?.strip_prefix("bytes=")?.strip_suffix('-')?.parse().ok(),
    }
}

async fn stream(State(shared): State<Shared>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    let Some(line) = shared.lines.lock().unwrap().get(&id).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cancelled = line.take_over();
    let range = headers.get(header::RANGE).cloned();
    let start = start_of(range.as_ref());
    let memory = line.memory.clone().filter(|_| start.is_some());
    let mut at = start.unwrap_or(0);

    let known = memory.as_ref().and_then(|m| m.from(at)).filter(|_| range.is_some());
    let (mut head, mut known, mut connection) = (HeaderMap::new(), known, None);
    let opened = line.opened.lock().unwrap().take().filter(|_| at == 0);
    let (mut early, mut beginning) = (Vec::new(), line.beginning(at));
    // The clock was started again: the tools could not join what follows to what
    // came before.
    let mut leaps = false;
    let status = if let Some((_, size, kind)) = &known {
        head.extend(kind.clone().map(|kind| (header::CONTENT_TYPE, kind)));
        head.insert(header::CONTENT_LENGTH, (size - at).into());
        head.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        let span = format!("bytes {at}-{}/{size}", size - 1);
        head.insert(header::CONTENT_RANGE, span.parse().expect("only digits"));
        StatusCode::PARTIAL_CONTENT
    } else {
        let (answer, permit) = match opened {
            Some(Opened { answer, permit, parts, read, beginning: looked, leaps: over }) => {
                (early, beginning, at, leaps) = (parts, looked, read, over);
                (answer, permit)
            }
            None => match connect(&shared, &line, range, &cancelled).await {
                Ok(connected) => {
                    line.clock.lock().unwrap().rewind();
                    connected
                }
                Err(status) => return status.into_response(),
            },
        };
        if let Some(memory) = &memory {
            memory.learn(&answer);
        }
        let told = [header::CONTENT_TYPE, header::CONTENT_LENGTH, header::CONTENT_RANGE, header::ACCEPT_RANGES];
        // The length of a recording is only the present one.
        let told = &told[..if line.is_recording() { 1 } else { 4 }];
        for name in told {
            head.extend(answer.headers().get(name).cloned().map(|value| (name.clone(), value)));
        }
        let status = answer.status();
        connection = Some((answer, permit));
        status
    };

    let (send, receive) = mpsc::channel(16);
    tokio::spawn(async move {
        if let Some((parts, size, _)) = known.take() {
            for part in parts {
                at += part.len() as u64;
                let sent = tokio::select! {
                    sent = send.send(Ok(part)) => sent.is_ok(),
                    () = cancelled.cancelled() => false,
                };
                if !sent {
                    return;
                }
            }
            if at >= size {
                return;
            }
            // The tools often jump elsewhere now: only go on if they want more.
            tokio::select! {
                all_taken = send.reserve_many(send.max_capacity()) => if all_taken.is_err() { return },
                () = cancelled.cancelled() => return,
            }
            let range = format!("bytes={at}-").parse().expect("only digits");
            connection = match connect(&shared, &line, Some(range), &cancelled).await {
                Ok((answer, permit)) if answer.status() == StatusCode::PARTIAL_CONTENT => Some((answer, permit)),
                _ => {
                    // An interrupted answer makes the tools ask again.
                    let _ = send.send(Err(std::io::Error::other("the source did not go on"))).await;
                    return;
                }
            };
        }
        let Some((mut answer, mut permit)) = connection else { return };
        let mut received = 0;
        let mut early = early.into_iter();
        loop {
            if let Some(part) = early.next() {
                if send.send(Ok(part)).await.is_err() {
                    break;
                }
                continue;
            }
            if leaps {
                break;
            }
            while (line.enough)() && !cancelled.is_cancelled() && !send.is_closed() {
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            let part = tokio::select! {
                part = answer.chunk() => part,
                () = cancelled.cancelled() => break,
                () = send.closed() => break,
            };
            if let (Sent::Recording { until }, Ok(None) | Err(_)) = (line.sent, &part) {
                drop(answer);
                tokio::time::sleep(SETTLE).await;
                drop(permit);
                // Nothing was kept there.
                if at == 0 {
                    return;
                }
                match go_on(&shared, &line, at, until, &cancelled, &send).await {
                    Some(more) => (answer, permit) = more,
                    None => {
                        let _ = send.send(Ok(beginning.finish())).await;
                        return;
                    }
                }
                continue;
            }
            let mut received_now = 0;
            let part = match part {
                Ok(Some(mut part)) => {
                    if line.sent != Sent::Film
                        && let Some(leap) = line.clock.lock().unwrap().read(&part)
                        && line.sent != Sent::Channel
                    {
                        part.truncate(leap);
                        leaps = true;
                    }
                    received_now = part.len() as u64;
                    let mut part = beginning.pass(part);
                    if leaps && !beginning.is_over() {
                        part = beginning.finish();
                    }
                    Ok(part)
                }
                Ok(None) => break,
                Err(e) => Err(std::io::Error::other(e.without_url())),
            };
            if let (Some(memory), Ok(part)) = (&memory, &part) {
                if received < KEPT_PER_CONNECTION {
                    memory.keep(at, part);
                }
                received += part.len() as u64;
            }
            at += received_now;
            if part.as_ref().is_ok_and(Bytes::is_empty) {
                continue;
            }
            let failed = part.is_err();
            let sent = tokio::select! {
                sent = send.send(part) => sent.is_ok(),
                () = cancelled.cancelled() => false,
            };
            if failed || !sent {
                break;
            }
        }
        drop(answer);
        tokio::time::sleep(SETTLE).await;
        drop(permit);
    });
    let body = futures_util::stream::unfold(receive, |mut r| async move { r.recv().await.map(|part| (part, r)) });
    (status, head, Body::from_stream(body)).into_response()
}

impl Relay {
    /// Listens on this machine only.
    pub async fn start() -> Result<Relay> {
        let http = Clients::new(|client| {
            client
                .user_agent("Canapp")
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(20))
                // An idle connection would still be counted.
                .pool_max_idle_per_host(0)
                .no_gzip()
        })?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.context("starting the relay")?;
        let address = format!("http://{}", listener.local_addr()?);
        let shared = Shared { lines: Lines::default(), http };
        let router = Router::new().route("/{id}", get(stream)).with_state(shared.clone());
        tokio::spawn(async move { axum::serve(listener, router).await });
        Ok(Relay { address, shared, films: Films::default() })
    }

    /// The local address that stands for `address` until it is closed. `public`: it only reaches the internet. `lost` says
    /// whether the source refuses to go on.
    pub fn open(
        &self,
        id: &str,
        (address, public): (Address, bool),
        sent: Sent,
        enough: Enough,
        lost: Arc<AtomicBool>,
        clock: Arc<Mutex<Clock>>,
    ) -> String {
        let memory = (sent == Sent::Film).then(|| {
            let mut films = self.films.lock().unwrap();
            let url = address();
            let known = films.iter().position(|(film, _)| *film == url).and_then(|i| films.remove(i));
            let film = known.unwrap_or_else(|| (url, Arc::default()));
            films.push_front(film.clone());
            films.truncate(FILMS_KEPT);
            film.1
        });
        let line = Line {
            address,
            public,
            sent,
            enough,
            lost,
            wanted: Mutex::default(),
            clock,
            opened: Mutex::default(),
            memory,
            connection: Arc::new(Semaphore::new(1)),
            current: Mutex::default(),
        };
        self.shared.lines.lock().unwrap().insert(id.to_owned(), Arc::new(line));
        format!("{}/{id}", self.address)
    }

    /// Connects to a recording, and reads until its clock is known, if it has
    /// one. The tools then go on with the same connection. `None` if the source
    /// kept nothing there.
    pub async fn look(&self, id: &str) -> Result<Option<Kept>> {
        let line = self.shared.lines.lock().unwrap().get(id).cloned().context("closed already")?;
        let cancelled = line.take_over();
        let connected = connect(&self.shared, &line, None, &cancelled).await;
        let (mut answer, permit) = match connected {
            Ok(connected) => connected,
            Err(StatusCode::NOT_FOUND) => return Ok(None),
            Err(_) => anyhow::bail!("the source does not answer"),
        };
        let mut parts = Vec::new();
        while !line.clock.lock().unwrap().is_known() {
            let part = tokio::select! {
                part = answer.chunk() => part.map_err(|e| e.without_url())?,
                () = cancelled.cancelled() => None,
            };
            let Some(part) = part else {
                drop(answer);
                tokio::time::sleep(SETTLE).await;
                drop(permit);
                return Ok(None);
            };
            line.clock.lock().unwrap().read(&part);
            parts.push(part);
        }
        let read = parts.iter().map(|part| part.len() as u64).sum();
        *line.opened.lock().unwrap() =
            Some(Opened { answer, permit, parts, read, beginning: Beginning::default(), leaps: false });
        let first = line.clock.lock().unwrap().first;
        Ok(Some(Kept { first }))
    }

    /// Reads on to where the recording is to start. `None` if there is no
    /// picture, or nothing from there on.
    pub async fn start_at(&self, id: &str, wanted: Wanted) -> Result<Option<Found>> {
        let line = self.shared.lines.lock().unwrap().get(id).cloned().context("closed already")?;
        let opened = line.opened.lock().unwrap().take();
        let Some(mut opened) = opened else { anyhow::bail!("closed already") };
        let cancelled = line.current.lock().unwrap().clone();
        *line.wanted.lock().unwrap() = Some(wanted);
        let mut beginning = line.beginning(0);
        let mut parts: Vec<Bytes> = Vec::new();
        for part in std::mem::take(&mut opened.parts) {
            parts.push(beginning.pass(part));
        }
        while !beginning.is_over() {
            let part = tokio::select! {
                part = opened.answer.chunk() => part.map_err(|e| e.without_url())?,
                () = cancelled.cancelled() => None,
            };
            let Some(part) = part else {
                parts.push(beginning.finish());
                break;
            };
            opened.read += part.len() as u64;
            if let Some(leap) = line.clock.lock().unwrap().read(&part) {
                // Another clock counts from there: this one is over.
                parts.push(beginning.pass(part.slice(..leap)));
                parts.push(beginning.finish());
                opened.leaps = true;
                break;
            }
            parts.push(beginning.pass(part));
        }
        parts.retain(|part| !part.is_empty());
        let found = beginning.found();
        *line.opened.lock().unwrap() = Some(Opened { parts, beginning, ..opened });
        Ok(found)
    }

    /// Returns once the connection to the source is closed.
    pub async fn close(&self, id: &str) {
        let line = self.shared.lines.lock().unwrap().remove(id);
        if let Some(line) = line {
            line.take_over();
            let opened = line.opened.lock().unwrap().take();
            if let Some(Opened { answer, permit, .. }) = opened {
                drop(answer);
                tokio::time::sleep(SETTLE).await;
                drop(permit);
            }
            drop(line.connection.acquire().await);
        }
    }
}
