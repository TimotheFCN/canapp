# Roadmap

Each step must be useful on its own before the next one starts.

## Status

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
| Android phone, tablet and TV                                                                                                 | Built, tried on emulators          |
| iPhone, iPad and Apple TV                                                                                                    | Built, tried on simulators         |
| Xtream-compatible output, Samsung, downloads                                                                                 | Missing                            |

## Order

1. **Catalogue:** import, matching, merging, search
2. **Server:** streams, limits, version choice, an Xtream-compatible output so
   that existing players can already be used
3. **Web app:** profiles, guide, continue watching
4. **Live rewind and catch-up**
5. **Android and Android TV**
6. **Samsung TV**
7. **iPhone, iPad and Apple TV**
8. **Offline downloads**

Later: recordings, and matches and events linked to their channel.

Stop point, kept from the start: after the catalogue step, compare it with the
existing setup on a real library. If it is not clearly better to browse, stop
there.

## Planned

Designed, not built yet.

### Output for other players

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

### Offline downloads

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

### Events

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
