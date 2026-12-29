# Streams and playback

How the server opens streams without exceeding what a subscription allows, chooses a version, and delivers it to a player.

## Slots

A slot is permission to hold one connection open on one login.

- The limit is read from the login (`max_connections`). The admin or owner can
  set a lower one, never a higher one. If the limit is unknown, assume 1.
- Slots are counted per login, then added up for a pool.
- A slot is reserved before connecting, in one atomic step, so two requests
  cannot take the last one.
- A slot belongs to the provider connection, not to the viewer. It is freed only
  when that connection has actually closed.
- Lost clients: a viewer that stops reporting is dropped after a short delay. An app
  keeps the name of its player on the device: closed while it played, it takes its own
  stream back instead of finding every slot taken.
- After a server restart, wait for old connections to expire before trusting
  the count.
- Catalogue and guide refreshes run one at a time per login.

### Use outside the server

A login may also be used in another app. The count can then be wrong, so:

- compare with the active connection count the source reports, when available;
- if the source refuses a stream, mark that slot busy for a while and try the
  next login;
- never retry in a tight loop.

### Priority

1. Someone watching now.
2. Recordings (protected: a viewer cannot take one over without confirming).
3. Loading ahead the film someone is watching.
4. Offline downloads.
5. Preloading the next channel.

Lower priorities give way to higher ones. Someone watching is never cut off
automatically. When the pool is full, the app offers: join a channel already
playing, watch something loaded or local, take over a stream if the profile is
allowed to, or be told when a slot is free.

Optional per-profile limit on pool slots, so one person cannot use them all.

### Sharing

- One live channel on one pool login uses one slot, however many people watch.
- Streams from personal sources are not shared between profiles.
- Films can load ahead to a capped disk cache, which frees the slot early.
  The cache follows the same access rule as the source it came from.

### Downloads

A film, an episode or a season can be kept on a phone or a tablet. Not channels, nor
in a browser or on a television.

- People choose among the versions there are, by quality and size. The size is a guess
  until the server has the file: the length, times what the source says a second takes,
  or what is usual for such a picture if it says nothing likely. Nothing is converted.
  An episode that the chosen version does not have comes from the one most like it.
- The server gets the file first, then the device copies it from the server. So the
  subscription is only used for as long as its source takes, whatever the network of
  the device, and once if several devices want the same file.
- It only uses a stream that nobody needs. Who wants to watch gets it at once, and
  the download goes on from there once it is free again for 5 seconds. A source that
  cannot resume starts the file again.
- FFmpeg puts the file in one MP4 that the system's player reads: the picture as it
  is, every sound (AAC, AC-3 and E-AC-3 as they are, the others as AAC), every
  subtitle made of text.
- The server's copy is deleted as soon as the devices have theirs, or after 7 days
  without a word from a device. It always leaves 5 GB free on the disk.
- A source that fails is tried again after 20 seconds, 2 minutes, 15 minutes, then
  every hour.
- The device regularly says what it has, and hears what it may still keep: what is
  missing from the answer, because its person lost the source, is deleted there.

On iPhone and iPad, the system does the copying, so it goes on while the app is
closed, on Wi-Fi only unless someone allows more in the settings. A connection that breaks goes on
from the same byte. What is on the device plays from there, even when the server
can be reached. A film larger than what is free there waits for room.

The app opens with the person who was there last, without waiting for the server. If
there is no network, or no answer after 4 seconds, Home shows what can be watched, and
turns into the usual one when the server answers. How far they got is sent later with
the time it happened, and does not replace what was watched since on another device.

## Playback

- Streams go through the server by default. Direct playback is an option.
- Version choice: drop what the device cannot play, apply the profile's language
  rules, then take the best quality the connection can sustain. On failure, try
  the next version.
- A stream has failed when the source refuses three times in a row, when a channel
  sends nothing for three times the length of its parts (at least 6 s), or when
  a film ends well before its length. The server then stops giving the playlist.
  The player asks for another version while it shows what it already received.
- A source can also show something else than the channel, which the server cannot
  see. The quality menu then has one more line, "Other version", when there are
  several of the same quality. The one left aside is avoided like a failed one, as
  long as the channel is watched.
- "Auto" takes the best quality that the screen shows: 4K as soon as it has more
  lines than Full HD, but never on a phone. When the network is too slow, it goes one step
  down, not below HD, and stays there for half an hour. Too slow is three parts in
  a row that take longer to come than to watch, one that does not come at all, or a
  picture that stops three times in two minutes. A quality or a version that a
  person chose is never changed.
- After a failure, versions of the same language and country come first, those
  that failed in the last 10 minutes after them, and other languages last. When
  nothing works, the person is told after about 15 s, or up to 25 s if the only
  source stays silent.
- With a pretend source, the picture stands still for 1.4 s in a film, 3 s when a
  channel breaks and 7 s when it goes silent.
- Rewind: server disk buffer first, then the source's catch-up.
- One idea of position: seconds from the start of a film, the time of day on a
  channel. The guide keeps the past of the channels that can be replayed.
- The time shown on a channel is that of the picture. The server reads the clock
  inside the stream: the earliest answer for a clock says when it was zero, so a file
  that starts late is noticed, and how late live comes is known. "Ten seconds back
  from live" is counted from what is on the screen.
- Where the source kept nothing, who goes back gets what is before, and the others
  what follows. Close to live, the player says so and stays live.
- Close to live is not live: only "back to live" leads there.
- Each source can have its own outgoing network route (for example a proxy).

### How a stream reaches the browser

```
source ── relay (one connection, closed before the next) ── FFmpeg ── HLS ── player
```

- The relay is the only thing that knows a source's address. Video tools open a
  new connection before closing the old one when they jump inside a file, which
  exceeds a one-stream limit. The relay closes first, waits for the source to
  notice, then opens.
- It stops reading when two minutes are ready ahead of the viewer, so a film
  nobody finishes is not downloaded. The playlist names no more than that either,
  even if a fast source sent more at once.
- A channel can only be shown from a whole picture. The relay leaves out what
  comes before the last one that is not after the wanted moment, and the pictures
  after it that need what was left out: with sound but no picture, or with those,
  Safari waits for ever or fails. The server tells the player where the wanted
  second is.
- The player moves there first and plays after: Safari can stand still when it is
  moved while it starts.
- "Paused" is what the person asked, never what the video element says. The element
  stops at each change of stream, and hls.js empties it when a part does not fit:
  nothing tells either, and the player plays again by itself.
- Not solved: when whole pictures are followed by some that lean on the group
  before ("open" groups), Safari damages the picture where a new part starts.
  Seen with a pretend channel in the simulator, not with a real one.
- The picture is copied, the sound becomes AAC, text subtitles become WebVTT.
- Tracks are named by language and purpose, never by what the file calls them
  ("European (Forced)"). A country is added only when two tracks differ by it.
- A file can hold thirty subtitles. One is kept per language, country and purpose:
  the first complete one. The number of lines and where the last one is, which
  files state, tell the empty, the damaged, and the "forced" ones nobody labelled.
  For sound, the one with the most channels is kept, and commentaries stay.
- A track without a language gets it from its name ("VFF"), if that says so.
- By default: the sound of the person's language and country, without audio
  description. With it, the subtitles for only the foreign parts, if there are
  any; with a sound in another language, the complete ones.
- Versions of one film differ: the Full HD file can have only the "forced" subtitles
  when the 4K one has them all. A source does not say so, and may not allow a second
  stream to look. So when someone hears another language and this version has no
  complete subtitles in theirs, the files of the other qualities are opened before it
  starts, once, for 3 s at most. What they have is remembered for the title, for all
  the episodes of a series. `Playing::subtitles_in` names the quality, and the
  subtitles menu of the Apple apps offers it.
- Who prefers the original sound hears the language the film was made in, which the
  metadata service knows; without it, English among several. If the file has
  neither, what the person understands. Never just the first track, which is
  often the one of the country the file comes from.
- Jumping inside what was received is immediate. Further away, the server starts
  again from there, at the nearest key frame before. Subtitles keep the film's
  own times, and the server measures where the playlist really starts, so that
  they match the picture and the clock is exact.

### How a stream reaches the Apple apps

AVPlayer, the system's player, reads the same playlist. Everything the server sends
is something it plays, so another engine (AetherEngine, VLC) would only weigh more:
AetherEngine itself hands such a playlist to AVPlayer. With it come the decoders of
the device, HDR, AirPlay and picture in picture. The buttons are the app's own, over
`AVPlayerLayer`.

- The app reads the playlist too. That tells what was received, which AVPlayer does
  not say, and whether the stream failed.
- `main.m3u8`, next to the playlist, names the picture and its subtitles, cut in parts
  like the picture. The system then draws them itself, so they follow into the small
  picture and to another screen. Without subtitles, the app takes the playlist alone.
- AVPlayer gives up after about seven complaints that the playlist stays the same, as when
  a film is paused, and what was ready goes with it. So the playlist grows by a part each time
  one is asked for, and never loses one. While a film is paused, the app asks for one more part
  from time to time. A player that gave up gets a new item, which goes on from the same place.
- Two minutes of a film are kept ready, or 150 MB if that is less: a mobile network stops for
  half a minute without anyone noticing. A channel only has what the source sent.
- When the network is gone, the app waits for it with the same stream, and goes on where the
  picture stopped. After a minute, the server has ended the stream or soon will: the app asks for
  the same version again. Only a stream that fails while the server answers counts against a version.
- A new stream starts at a whole picture, often a few seconds before the wanted moment. The
  app begins exactly at that moment.
- It reads the playlist again only after the length of a part. Started with a single part
  of a channel, it stands still a moment later: the app waits until it has a little more than
  the longest part, for 1.5 s at most. With fewer than three parts, it also does not
  start where it is asked to.
- Subtitles chosen while it plays only show after a jump to the same place.
- On an Apple TV, the app gives the television the frame rate and range of the film,
  if the settings of the device allow it.
