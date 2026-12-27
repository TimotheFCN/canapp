# Canapp: design notes

This describes the whole plan. What exists today:

| Part                                                                                                                         | State                              |
| ---------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| Import, reading of names, matching, versions, search by title, person or programme                                           | Built                              |
| TV guide (XMLTV), channel topics, event channels                                                                             | Built                              |
| Profiles, continue watching, favourites                                                                                      | Built                              |
| Streams: version choice, limit per source, sharing a channel                                                                 | Built                              |
| Live pause and rewind (30 minutes, in the player)                                                                            | Built                              |
| Web app (French and English)                                                                                                 | Built, tried with a real source    |
| Metadata service (TMDB): posters, descriptions, matching, adult films                                                        | Built                              |
| Encryption of source logins and of the TMDB key                                                                              | Built                              |
| Accounts, sign-in with a password or a code, administration                                                                  | Built                              |
| Personal sources                                                                                                             | Built, tried with pretend sources  |
| Children's profile, age ratings                                                                                              | Built                              |
| This evening's programmes, similar titles                                                                                    | Built                              |
| Suggestions from what each person watches, popular titles, streaming platforms in each person's order                        | Built                              |
| Picture and sound of a film or series, shown before it is played                                                             | Built                              |
| Switching version or source when a stream fails                                                                              | Built, tried with a pretend source |
| Going back on a channel, for days if the source keeps it: one timeline across programmes, with the exact time of the picture | Built, tried with a real source    |
| Quality choice in the player                                                                                                 | Built, tried with a real source    |
| Recordings                                                                                                                   | Missing                            |
| Xtream-compatible output, Android, Samsung, Apple, downloads                                                                 | Missing                            |

## Measured with a real source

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

## Goal

A self-hosted live TV, film and series service with a simple, polished
experience on every screen. Free and open source. It ships with no content,
no playlists and no provider names: users add their own sources and are
responsible for them.

## Stack

| Part                   | Choice                                                                   |
| ---------------------- | ------------------------------------------------------------------------ |
| Server                 | Rust, SQLite, FFmpeg                                                     |
| Android phone and TV   | Kotlin, Compose, Media3                                                  |
| iPhone, iPad, Apple TV | Swift, SwiftUI, AetherEngine                                             |
| Browser and Samsung TV | TypeScript, React; separate desktop and TV interfaces; AVPlay on Samsung |

The server makes the decisions and the apps stay thin. One API definition
generates the client code for all apps.

Reference server: 2 ARM cores, 11 GB of memory, no video hardware. Video is
never converted by default. Audio conversion and repackaging are allowed.

## Accounts

| Kind                                       | People           | Administers the server |
| ------------------------------------------ | ---------------- | ---------------------- |
| Administrator: the first account, only one | One profile      | Yes                    |
| Personal                                   | One profile      | No                     |
| Shared                                     | Several profiles | No                     |

- Only the administrator adds accounts. A personal account can become shared, not
  the other way round.
- Every address of the API, streams included, needs a signed-in device, except
  signing in. A request that names a profile of another account, and any
  administration address for the others, answers "not found".
- A device stays signed in. It holds a random cookie; the server only keeps its
  SHA-256. Passwords are kept as Argon2 hashes.
- A new device can show a six-digit code instead, valid for 10 minutes. Someone
  types it on a signed-in device; the administrator can do it for any account.
- The password is asked again, if it was not given in the last 15 minutes, to
  connect or sign out another device, change the password, or administer.
- After 5 wrong passwords an account waits 5 seconds, then up to 80. A new password
  from the administrator signs out all devices of that account.

## Sources and ownership

A **source** is one place content comes from (Xtream account, network tuner,
local files). A **login** is one set of credentials on a source, with its own
stream limit. A source is for everyone, or for one account:

| For         | Added by          | Usable by                            |
| ----------- | ----------------- | ------------------------------------ |
| Everyone    | The administrator | Every account                        |
| One account | The administrator | That account only, before the others |

Only the administrator adds sources: otherwise anyone with an account could make the
server open any address. A source leaves with the account it is for.

What someone may see is decided in one place. The connection that reads the database
knows who asks, and the names `title` and `version` stand there for what this person
may see. A new screen cannot forget the rule. The same place hides from a child's
profile what is not for children.

### Catalogue

- Title information (poster, description, cast) is stored once and shared.
- Availability is stored per source. A person sees a title or channel only if
  a source of their account, or one for everyone, has it.
- Versions from every usable source are merged under one title.
- Progress, favourites and language choices belong to the profile and the
  title, not to the source. Changing subscription does not lose them.

### From source entries to titles

Search never queries a source. It searches our own catalogue, so results look
the same whatever the source's format.

1. **Import**: the connector stores each source entry unchanged.
2. **Read**: extract facts (title, year, language, quality, ID, guide ID) from
   fields, categories and names. Every fact records where it came from.
3. **Identify**: link the entry to one film, series or channel, with a
   confidence level.
4. **Group**: entries with the same identity become versions of one title.

Identification of films and series:

- Never trust a supplied ID alone. Accept it when title or alternative title and
  year agree with the metadata.
- On disagreement, search by title and year. If still unclear, keep the entry as
  its own title rather than merge it wrongly.
- Manual corrections are kept across refreshes.

- An ID that is only close (same year but another name, or a year apart) loses
  against the one title with exactly this name and year.
- An ID the metadata service does not have is no ID.
- A film whose real length, seen when it is played, is under 80 % or over 140 % of
  the expected one is probably another film. That version goes last, and when
  Canapp chose it, it tries the next one.
- Episodes get their name and picture from the metadata service only if the source
  numbers the season the same way.

Identification of channels: same normalised name in the same country. Guide IDs
are too often wrong to merge channels; they only attach a guide.
Separators ("--- SPORTS ---") are not channels. Event-only channels are kept
apart and hidden when nothing is on. Time-shifted (+1) channels stay distinct.

Quality and language facts, strongest first:

1. measured by us when the stream was played;
2. technical details declared by the source;
3. category or name label ("4K", "VOST").

Languages and subtitles are often unknown until a file is opened. The app says
"unknown" rather than guessing.

Categories are split by meaning: genre, quality, language, or collection. Only
collections may appear as rows; genres come from the metadata.

### All countries

Nothing about a country is written in code.

- Prefixes, quality and language words, genres, channel topics, event patterns
  and adult categories are data (`server/src/rules.toml`). A country is a line.
- Each profile has an interface language and a home country. Home channels come
  first; another country is one menu away.
- Names are compared in any alphabet. Accents are ignored only in scripts where
  they are optional.
- Guide times are stored in UTC and shown in the device's time zone.
- Texts of the web app are typed: a language that misses one does not compile.
- They use the words of streaming apps ("Profile", "Audio and subtitles",
  "Loading…"), each written in its own language rather than translated. No sentence
  explains what is clear without it, and the app does not speak of itself.
- Later: right-to-left languages, titles and descriptions in each profile's
  language.
- No channel numbers. They are only the same for everybody for some thirty free
  channels in a few countries; each operator has its own for the rest, and the only
  complete lists found are paid and may not be used by an app like this one.
- A channel is from the country of its source only if its name says nothing else.
  "DE-4K | ..." is from Germany, and a mark nobody knows ("HINDI | ...") puts it
  with the other countries, the last of the list.
- No channel is named in the code. One without programmes that has the name of a
  programme of another channel of its country carries only that show: it goes with
  the non-stop channels. On a real source this finds 16 channels of 11,000, all of
  one show. In every list, channels without programmes come after the others.

### Adult content

Titles from adult categories are never shown or found. Some sources also put such
titles in ordinary categories: those are hidden once the metadata service has marked
them as adult or erotic. A title it does not know stays visible.

### Children

- A title shows its age rating in the country of the server's language, if it has one.
- A child's profile works the other way round from the rest: it only shows what is
  known to be for children. A film or series must be labelled for families, and rated
  10 or less in each of the countries we read. Without a rating, or without the
  metadata service, it is not shown.
- It has no channels. Sources file cartoons for adults and evening channels under
  "kids", so nothing reliable says which are for children.
- On a shared account, a profile can have a 4-digit code. The server keeps the
  profile closed to a device until the code is given, for an hour. Once the account
  has a child's profile or a code, changing its profiles asks for the password.

### The metadata service

- The admin gives their own TMDB key and the language of titles. Without one, what
  the sources say is shown.
- What someone opens is asked at once. The rest follows in the background: what
  people watch first, then the newest titles, at half of the speed allowed.
- An answer is shown at once. Matching everything again takes seconds, so it happens
  at the end, and every ten minutes meanwhile.
- A person's name finds what they made. What is similar comes from the service, then
  from the same people, genres and years.
- Suggestions are computed here. Each title a person watched or kept points to
  those the service finds alike; they add up, and count more when they are recent,
  close to several titles, of a genre this person likes, and well known.
- Streaming platforms come from the service too (JustWatch's data), for the country
  of the profile. A dozen are shown: those whose titles are the most popular and that
  are the best known there. Ways to pay for the same one count as one. Each person
  can put them in their own order.
- Answers are asked again after four months (two weeks for recent titles) and
  deleted after six, as their terms require.
- The number of people who rated a title says how well known it is. It orders
  search, suggestions and the first screen.
- One language per server for now. Titles are found by their name in any language.

### Several sources at once

Any number of sources, of any kind, feed one catalogue. The merge happens per
title and per channel, and is computed for what each profile may use.

- Text, posters and cast come from the metadata service, so sources cannot
  conflict on them. Source data is only used when nothing else exists.
- Choosing a version: playable on the device, then language, then quality, then
  a source with a free slot, then reliability, then the admin's source order.
  A small quality gain never justifies taking the last free slot.
- Reliability is measured per source: start time, failures, interruptions.
- Series are merged per episode, so one source can fill gaps in another. Keep the
  same source and language from one episode to the next when possible. Unusual
  numbering that does not match the metadata is kept separate, not guessed.
- A channel has one guide, taken from the best available source. Catch-up belongs
  to a source: use the one that has the programme, even if live comes from another.
- If a live stream fails, switch to another source. Sources are not in sync, so a
  jump of some seconds is expected and shown honestly.
- Each source refreshes on its own. One that is down keeps its last known entries,
  marked unavailable after repeated failures.
- Removing a source removes its versions only. Titles nobody can play any more
  disappear from browsing, but progress and favourites are kept.
- Merges can be undone by hand, and the choice survives refreshes.

Source shapes to support:

| Shape                                           | Handling                                 |
| ----------------------------------------------- | ---------------------------------------- |
| One entry per quality                           | Group as versions                        |
| One entry per language                          | Group as versions, language as a fact    |
| One file with several audio tracks              | One version, several languages           |
| Adaptive stream (several qualities in one link) | One version, quality range               |
| No IDs or technical details                     | Title and year matching, measure on play |

Naming habits (prefixes, separators, tags) are described by rules stored as data,
suggested automatically at import and editable. No provider is named in the code.

### Privacy

- Credentials are encrypted at rest, never returned by the API, never logged. The
  key is in its own file, so that a copy of the database alone reveals nothing.
- The admin can see that a personal source exists, its health and its slot use,
  and can remove it. The admin cannot read its credentials in the app.
  (Someone with full access to the machine could still recover them.)
- "Who is watching" shows pool streams. Personal streams appear only as
  bandwidth use.

## Slots

A slot is permission to hold one connection open on one login.

- The limit is read from the login (`max_connections`). The admin or owner can
  set a lower one, never a higher one. If the limit is unknown, assume 1.
- Slots are counted per login, then added up for a pool.
- A slot is reserved before connecting, in one atomic step, so two requests
  cannot take the last one.
- A slot belongs to the provider connection, not to the viewer. It is freed only
  when that connection has actually closed.
- Lost clients: a viewer that stops reporting is dropped after a short delay.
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
  nobody finishes is not downloaded.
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
- Who prefers the original sound hears the language the film was made in, which the
  metadata service knows; without it, English among several. If the file has
  neither, what the person understands. Never just the first track, which is
  often the one of the country the file comes from.
- Jumping inside what was received is immediate. Further away, the server starts
  again from there, at the nearest key frame before. Subtitles keep the film's
  own times, and the server measures where the playlist really starts, so that
  they match the picture and the clock is exact.

## The web app

For everyone at home, including people who do not like computers.

- Four places, always visible, always named: home, live, films, series. Search
  and the profile are apart.
- One main button per screen, in the only bright colour. Yellow means "act here"
  or shows how far something is. What is chosen is white: a white pill among a
  few, a mark in a list.
- What is on the screen lights the room: a film, a channel or a platform colours
  the whole page, and a person their own pages. It is one picture of 48 points,
  painted once and made as large as the screen.
- Surfaces are quiet: no rims, shine, glow or gradients on buttons and panels.
  The pictures are what shines. What stays while the page moves under it (the bar
  at the top, the places at the bottom of a phone, a menu) is dark glass: one
  tint and one blur, with straight edges and without a fade.
- iPhones come first when it is about speed, and Safari draws differently from
  Chrome: measure there. No blur, mask or filter on what scrolls, at most the two bars and
  one menu of glass at a time, and movements only of `transform` and `opacity`.
  WebKit for Linux does not draw glass at all: look at it on a simulator.
- The place where one is stays marked inside it: a film is among the films.
- One kind of menu for every choice: it grows from its button on a large screen,
  comes from below on a phone, where it can be pulled down, and from the side on
  a phone held sideways. The names are short, without a sentence under them.
- Settings are lines in groups. A line shows its value and opens its choice, which
  is saved at once.
- Words before icons. Text of 17 px or more, targets of 44 px or more.
- Technical words only where someone asked for them, and second. For the versions
  of a film, the questions are which language, then which quality. Several files
  that answer the same are one line, with the others behind it.
- Every problem says what happened and what to do next.
- Movement explains: a poster travels to its page, sheets come from where
  they were opened. Nothing moves by itself. Reduced motion is respected.
- The controls of the player lie on the picture itself: a thin line and one row of
  buttons without a panel. The line of a channel has no names, which overlap as
  soon as programmes are short: they appear under the hand.
- Around the line and the buttons, nothing is pressed: a press that misses the line
  by a little must not pause the picture behind.
- The programmes of a channel open in the player, at the one that is watched:
  beside the picture, and they stay to try another; under it on a phone held
  upright, where they give their place back to the buttons.
- Sound and subtitles are two tabs that say what is chosen in both, never two
  lists that look the same one after the other.
- The keyboard's media keys and the lock screen control the player.
- On a phone held upright, the controls are under the picture and always there.
  On its side they are over the picture, and leave like everywhere else.
- Full screen on an iPhone is the phone's own player, the same in every browser. It
  only knows the video element, so that one tells the truth: its time is that of
  the film (a gap in the playlist stands for what is before the start), its length
  is that of the whole film, and it carries the subtitles. A jump to what was not
  received asks for another stream. iOS pauses twice while it closes: who watched
  goes on watching.
- Dark only for now, like a room where one watches television.

## Event channels (version 1)

Channels such as "LIVE 1" or "EVENTS 3" carry something only during an event.

- Recognised at import by naming rules, and correctable by the admin.
- Qualities and sources of the same numbered channel are merged as usual.
- Kept out of the normal channel list, in an "Events" section grouped by
  broadcaster and sorted by number. Still searchable, and can be favourites.
- The app does not say what is on. Users open a channel to check.
- A guide shared by several numbered channels is ignored: showing nothing is
  better than showing the wrong match.
- A channel with nothing on shows "nothing on right now", not an error, and its
  slot is freed at once.

## Events (later, not in version 1)

Event channels ("LIVE 1", "EVENTS 3") carry something only while an event is on.
Their name rarely says what, and their guide is often empty or wrong. So an event
is its own object, not a channel or a guide entry.

**Event**: title, sport, competition, teams, start time, expected broadcasters.
Comes from a sports schedule service, set up by the admin.

**Event channel**: recognised at import by naming rules ("live N", "event",
"only on live", numbered series with an empty guide). Hidden from the normal
channel list. All qualities and sources of the same numbered channel are merged.

Linking an event to a channel, strongest first:

1. A user or the admin confirmed it.
2. The stream name contains the event (teams or title, and time).
3. The channel's own guide says so. A guide shared by several numbered channels
   is ignored, since it cannot be right for all of them.
4. A published schedule names the exact channel.
5. Only the broadcaster is known: the event has several candidates.

A link expires when the event ends. It is never reused for the next event.

With several candidates, the app says it does not know and shows them as a
picture grid. The server takes one still per candidate, one channel at a time,
near the start time, on a free slot only, with a cap on how many it opens, and
only when somebody opens the event. One tap picks the channel and confirms the
link for everyone allowed to use that source.

Also:

- A stream that opens but shows a holding card or nothing is "not started yet".
- Favourite teams and competitions, with reminders.
- Recording follows the event, not a fixed time: start early, continue past the
  expected end, stop when the stream ends or a limit is reached.
- "From the beginning" and replays use the buffer or the source's catch-up from
  the event's start time.
- Scores are hidden by default for events the profile has not watched.

## Continue watching

Stored on the server, per profile and per title or episode.

- Apps report the position regularly, and on pause, stop and app switch.
- Started: after 2 minutes. Finished: when the credits start if known, otherwise
  at 92 % for films and episodes. Values are settings, not constants.
- One row, most recent first, one card per film or series. After a finished
  episode, the card shows the next one. Finished films leave the row.
- When a new episode arrives for a series the profile was up to date with, the
  series comes back into the row.
- The user can remove a card, and mark anything watched or unwatched, including a
  whole season.
- Store position and duration. Versions can differ in length (other cut, other
  frame rate): scale the position when the lengths are close, otherwise resume a
  little earlier and say so.
- Recordings are resumable too. Channels are not, live or in the past: the row is
  for what one means to finish.
- Conflicts between devices: the most recent viewing wins, not the furthest
  position. Offline viewing is sent with the time it happened.
- Import of watched history from Jellyfin, matched by metadata ID.

## Offline downloads

Phones and tablets (Android, iPhone, iPad). Not offered in browsers or on TVs.

- Films, episodes, seasons, recordings. Not live channels.
- The user picks among existing versions, with the size shown. No conversion, so
  no smaller size than the sources provide.
- The server fetches the file once (load-ahead cache), frees the slot, then the
  device copies it from the server. Interrupted copies resume. If several devices
  want the same file, it is fetched once.
- Fetching runs at low priority: it uses a free slot only, and gives way to
  viewers and recordings. If the source cannot resume, it starts that file again.
- Server copies are temporary and count against the disk cap.
- All audio tracks and subtitles are kept, with poster and description.
- Series option: keep the next N episodes, delete watched ones. Wi-Fi only by
  default. Storage limit per device.
- Progress made offline is synchronised on reconnection.
- Each source has an "allow downloads" switch: on for local files, off by default
  for remote sources.
- When a profile loses access to a source, its downloads are removed the next
  time the device connects.

## Output for other players

The server also offers an Xtream-compatible output, so existing players work
before our own apps exist.

- Each profile gets its own generated login, which can be revoked. It is never a
  source's login.
- Titles are already merged: one entry per title, best version chosen by the
  server from the player's declared profile (set by hand, since other players do
  not say what they can play).
- Slots, sharing and access rules apply exactly as in our apps.
- Progress is approximate: most players do not report it, so the server estimates
  it from what was streamed.

## Build order

Server first: catalogue, then streams and the output above, then the web app.
The browser is the only app for now. Live rewind and recordings follow. Android,
Samsung, Apple and downloads come later.
See the README roadmap.

Stop point: after the catalogue step, compare it with the existing setup on a
real library. If it is not clearly better to browse, stop there.

## Rules to test with generated random situations

1. Open connections on a login never exceed its limit.
2. Every slot is released once its connection has ended.
3. A profile never sees or uses a source it has no right to.
4. Someone watching is never cut off by a lower priority.
5. A version the device cannot play is never chosen when a playable one exists.
6. A failed or partial refresh never wipes the catalogue or progress.
7. Two entries whose titles and years clearly differ are never merged, even with
   the same supplied ID.
8. Progress reports arriving late, twice or out of order give the same result as
   when they arrive in order.
9. A download never delays or stops someone watching.
10. (Later) An event is never shown as linked to a channel with certainty unless a rule of
    level 1 to 4 says so.

Tests use a fake provider with limits of 1, 2 and 4 streams. Automated tests
never use a real account.

## Open questions

- Can a user share a personal source with chosen profiles? Not in version 1.
- Default for new profiles: pool only is proposed.
- Event schedules (first check, December 2026). Matches, times and broadcasters:
  widely available. Exact numbered channel: published in France for some
  competitions, seen in a press listing for the Champions League (a match on
  "Canal+ Live 3"). The league's own site is used for Ligue 1 channels by another
  player. Some TV guide sites have pages for numbered channels (Canal+ Live 1-3,
  RMC Sport Live 3-4, beIN Max 4-10); their content was not checked. TheSportsDB's
  free TV listing returned no French rows for three sample days. To do: terms of
  use, reliability, how early it is published.
- Does a source's "Live 3" carry the official "Live 3"? To check during a real
  match day before trusting level 4 links.
