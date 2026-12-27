# Measurements

What was measured against a real source. Several decisions in the other pages come from these numbers.

On a laptop, with a catalogue of about 50,000 entries: import and guide in 23 s,
channels start in 1.6 s, films in 3 to 4 s, a jump inside a film takes 1 to 1.5 s.

- Each new connection to the source takes 0.6 to 0.8 s. The relay therefore
  remembers the start and the index of a film.
- A past moment of a channel starts in 1 to 3 s, and a jump takes about 1 s. The
  source is asked for a new file from the wanted minute, cut anywhere. Some
  channels send a whole picture only every ten seconds.
- That file is the minutes joined together, up to a few seconds ago, and its bytes
  never change. The relay asks for what follows from the same byte every 5 s, so
  a person can stay a minute behind live without a stop.
- A source sends a third of such a file at once, then paces the rest by its size
  over the minutes asked for. Asking for minutes to come makes it crawl.
- What a source keeps can stop for minutes while the channel itself works. A
  missing past never counts against the channel. Asked for a missing minute, the
  source sends the next one it has, without saying so.
- Live comes 0 to 100 s later than the same picture is in the recording, depending
  on the channel, and starts with about 20 s that were waiting.
- The times inside a channel's stream are the same live and in the recording, and
  do not drift by a second in hours, until its encoder is started again.
- A channel can change its tracks and its format at any time, and send a whole
  picture only every ten seconds. FFmpeg refuses to start if it saw none.
- Parts follow the film's own key frames: 2 to 3 s for channels, up to 10 s for
  films. Limits are counted in seconds, never in parts.
- A browser's hardware decoder can crash. hls.js does not report it, so the player
  listens to the video element and starts again.

With the metadata service, asked 20 times a second:

- About 39,600 films and series are described in 35 minutes. The app can be used
  meanwhile, and a title that someone opens is asked about at once (0.1 to 0.2 s).
- Films shown twice, with the same name and year, went from 136 to 37, and series
  from 14 to 7. Those looked at are different works that share a name.
- Two adult films filed under ordinary categories are now hidden. The service's
  "softcore" mark is not used: it also hides ordinary films and series.
- Matching everything again takes 7 s and 350 MB of memory. Reading has its own
  connection to the database, so meanwhile the home page still answers in 0.2 s.
  Saving something waits until the end, without holding up other requests.
