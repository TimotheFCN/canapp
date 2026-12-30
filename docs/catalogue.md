# Sources and catalogue

How entries from many sources become one clean catalogue of titles and channels, and who may see what.

## Sources and ownership

A **source** is an Xtream-compatible service: an address, a login, and the number of
streams it allows.

| Added by          | Usable by                                                     |
| ----------------- | ------------------------------------------------------------- |
| The administrator | Every account, those to come too, or only the accounts chosen |
| An account        | That account only. It leaves with it                          |

- Accounts may add their own sources, unless the administrator turns that off for one.
  What such an account added before stays, until it removes it.
- What an account adds only reaches public addresses, checked again each time a name
  is looked up, and no file that names other addresses is opened: otherwise anyone with an
  account could make the server open what is next to it.
  [`--local-sources`](self-hosting.md#subscriptions-on-your-own-network) lifts this.
- Nobody hears of the sources of others. The administrator only sees how many an account
  added. Two accounts can use the same name.

What someone may see is decided in one place. The connection that reads the database
knows who asks, and the names `title` and `version` stand there for what this person
may see. A new screen cannot forget the rule. The same place hides from a child's
profile what is not for children.

## Catalogue

- What the metadata service says of a title is stored once and shared.
- Availability is stored per source. A person sees a title or channel only if
  a source they may use has it.
- Versions from every usable source are merged under one title. Its name, picture,
  description and number of versions come from these only: people who may use different
  sources can see the same title differently, so it is kept once for each set of sources.
- Progress and favourites belong to the profile and the title, not to the source.
  Changing subscription does not lose them.

## From source entries to titles

Search never queries a source. It searches our own catalogue, so results look
the same whatever the source's format.

1. **Import**: each source entry is stored unchanged.
2. **Read**: facts (title, year, language, quality, ID, guide ID) are taken from
   fields, categories and names.
3. **Identify**: the entry is linked to one film, series or channel, with a doubt
   when something does not agree.
4. **Group**: entries with the same identity become versions of one title.

Identification of films and series:

- An ID given by a source is never trusted alone: it is compared with the title and
  the year. When they disagree, the title and the year are searched instead. If that
  finds nothing sure, the entry stays a title of its own rather than being merged
  wrongly.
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
Separators ("--- SPORTS ---") are not channels. Time-shifted (+1) channels stay
distinct.

Quality and language facts, strongest first:

1. measured by the server when the stream was played;
2. technical details declared by the source;
3. category or name label ("4K", "VOST").

## All countries

- Prefixes, quality and language words, genres, channel topics, event patterns
  and adult categories are data (`server/src/catalogue/rules.toml`), not code. A country
  is a line. `canapp --rules` uses another file.
- Each profile has an interface language and a home country. Home channels come
  first; another country is one menu away.
- Names are compared in any alphabet. Accents are ignored only in scripts where
  they are optional.
- Guide times are stored in UTC and shown in the device's time zone.
- Texts of the web app are typed: a language that misses one does not compile.
- They use the words of streaming apps ("Profile", "Audio and subtitles",
  "Loading…"), each written in its own language rather than translated. No sentence
  explains what is clear without it, and the app does not speak of itself.
- No channel numbers. They are only the same for everybody for some thirty free
  channels in a few countries; each operator has its own for the rest, and the only
  complete lists found are paid and may not be used by an app like this one.
- A channel is from the country of its source only if its name says nothing else.
  "DE-4K | ..." is from Germany, and a mark nobody knows ("HINDI | ...") puts it
  with the other countries, the last of the list.
- No channel is named in the code. One without programmes that has the name of a
  programme of another channel of its country carries only that show: it goes with
  the non-stop channels. Channels without programmes are listed after the others.

## Adult content

Titles from adult categories are never shown or found. Some sources also put such
titles in ordinary categories: those are hidden once the metadata service has marked
them as adult. A title it does not know stays visible.

## Children

- A title shows its age rating in the country of the server's language, if it has one.
- A child's profile works the other way round from the rest: it only shows what is
  known to be for children. A film or series must be labelled for families, and rated
  10 or less in each of the countries we read. Without a rating, or without the
  metadata service, it is not shown.
- It has no channels. Sources file cartoons for adults and evening channels under
  "kids", so nothing reliable says which are for children.
- On a shared account, a profile can have a 4-digit code. The server keeps the
  profile closed to a device until the code is given, and again after an hour without use. Once the account
  has a child's profile or a code, changing its profiles asks for the password.

## The metadata service

- The admin gives their own TMDB key and the language of titles. It serves the whole
  server, the sources that accounts add included. Without one, what the sources say is shown.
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

Any number of sources feed one catalogue. The merge happens per title and per channel,
and each person sees the part they may use.

- Text, posters and cast come from the metadata service, so sources cannot
  conflict on them. Source data is only used when nothing else exists.
- Which version plays: one in the person's language, that did not fail in the last 10
  minutes, from a source of their own first, then from one for some accounts only, then
  the best picture for the screen. A
  source without a free stream is passed over.
- Series are merged per episode, so one source can fill gaps in another.
- A channel has one guide. Going back in time belongs to a source: the one that has
  the programme is used, even if live comes from another.
- If a stream fails, another source takes over. Sources are not in sync, so a channel
  can jump by some seconds.
- A source that is down keeps its last known entries. Its catalogue is not replaced by
  a much smaller one either.
- Removing a source removes its versions only. Titles nobody can play any more
  disappear from browsing, but progress and favourites are kept.

## Event channels

Channels such as "LIVE 1" or "EVENTS 3" carry something only during an event.

- They are recognised at import by naming rules, and are in a group of their own, so
  that they do not hide the others. Search finds them too.
- A guide shared by several numbered channels is ignored: showing nothing is
  better than showing the wrong match.

## Privacy

- Credentials are encrypted at rest, never returned by the API, never logged. The
  key is in its own file, so that a copy of the database alone reveals nothing.
- The app never shows a login again, not even to who gave it. Someone with full access to
  the machine could still recover it.
