# Sources and catalogue

How entries from many sources become one clean catalogue of titles and channels, and who may see what.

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

## Catalogue

- Title information (poster, description, cast) is stored once and shared.
- Availability is stored per source. A person sees a title or channel only if
  a source of their account, or one for everyone, has it.
- Versions from every usable source are merged under one title.
- Progress, favourites and language choices belong to the profile and the
  title, not to the source. Changing subscription does not lose them.

## From source entries to titles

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

## All countries

Nothing about a country is written in code.

- Prefixes, quality and language words, genres, channel topics, event patterns
  and adult categories are data (`server/src/catalogue/rules.toml`). A country is a line.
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

## Adult content

Titles from adult categories are never shown or found. Some sources also put such
titles in ordinary categories: those are hidden once the metadata service has marked
them as adult or erotic. A title it does not know stays visible.

## Children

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

## The metadata service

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

## Several sources at once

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

## Event channels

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

## Privacy

- Credentials are encrypted at rest, never returned by the API, never logged. The
  key is in its own file, so that a copy of the database alone reveals nothing.
- The admin can see that a personal source exists, its health and its slot use,
  and can remove it. The admin cannot read its credentials in the app.
  (Someone with full access to the machine could still recover them.)
- "Who is watching" shows pool streams. Personal streams appear only as
  bandwidth use.
