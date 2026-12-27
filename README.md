# Canapp

**Your live TV, films and series in one place, on every screen.**

Canapp is a free, open-source home media service. You connect the sources you
have: a TV subscription, an aerial tuner, your own films. Canapp turns them into
one clean catalogue, with a TV guide, a profile for each person and apps that
simply play what you choose.

> **Status: early development.** The server and the web app work, but few people
> have tried them: keep them on your home network or a private one. This page
> describes the goal; the [design notes](DESIGN.md) say what exists today.

## Try it

You need Rust, Node.js with pnpm, and FFmpeg.

```sh
cd web && pnpm install && pnpm run build && cd ..
cargo run --release -p canapp -- serve --pages web/dist
```

Open http://127.0.0.1:8100. The first account you create administers the server.
If its password is forgotten, `canapp reset-password` prints a new one. Without a
subscription, `cargo run --release -p fake-provider`
starts a pretend one on http://127.0.0.1:8200 (user `someone`, password
`not-a-secret`).

Posters and descriptions need a free key from
[TMDB](https://www.themoviedb.org/settings/api), given in the administration. A large
catalogue takes about half an hour to complete, and can be used meanwhile.

Subscriptions are managed in the administration, or by scripts with
`canapp add-source` (its details as JSON on standard input, so that the password
never shows in the list of processes) and `canapp remove-source <name>`.

`cargo test` checks everything against pretend sources. After a change to the
API, `pnpm run api` in `web` updates its client.

## Why

Media servers are great for files you own, but struggle with live TV and very
large online catalogues. TV player apps are fast, but each device is on its own.
Neither deals well with the same film listed eight times.

Canapp has one goal: **you press play, and the right thing plays.**

## What it does

### One title, one card

The same film from three sources in four qualities is one card. Canapp picks the
version that suits your screen, your language and your connection. If it fails,
Canapp tries the next one. You can still choose a version yourself, or change the
quality while you watch. The picture and sound quality are shown before you start.

### Something to watch tonight

- Suggestions from what each person watches, computed on your server
- What is popular now, and what is similar to a title you liked
- Films and series by the platform they come from (Netflix, Disney+, Canal+...) in
  your country, with your favourite platforms first

### Live TV that feels like TV

- A full guide, with what is on now, next and this evening
- Programmes found by name, on every channel
- Pause, or drag back to any moment, across programmes: to the start of one, or
  days ago when the source keeps it. You see when the picture was broadcast, and
  how far behind live you are
- Channel changes designed to be quick
- Recordings

### Event channels, kept tidy

Channels that only broadcast during special events have their own section, grouped
by broadcaster, so they do not clutter the channel list. Finding the right match
for you is an idea for later.

### A space for each person

- An account for one person, or one that several share, each with their profile.
  One account, always of one person, administers the server
- A new television or phone signs in with a short code typed on another device
- Own profile, favourites and suggestions
- A children's profile, with only the films and series rated for them
- A PIN on a profile, so that a child stays in their own
- Preferred audio and subtitle languages, set once
- One clear choice per language for sound and subtitles, however many a file holds
- **Continue watching** on any device, from where you stopped
- Next episode ready when you finish one

### Several sources, one catalogue

Connect as many sources as you like. They fill each other's gaps and back each
other up. A subscription can be for the whole household, or for one account only.

### No surprise cut-offs

Many subscriptions limit how many streams can run at once. Canapp keeps count,
shares a channel between everyone watching it, and tells you clearly when all
streams are in use. It never interrupts someone who is watching to make room.

### Offline

Download films and episodes to a phone or tablet, when the source allows it.

## Screens

| Screen                                       | App                                          |
| -------------------------------------------- | -------------------------------------------- |
| Any web browser                              | Web app, included with the server            |
| Samsung TV                                   | TV app                                       |
| Android phone, tablet, Android TV, Google TV | Native app                                   |
| iPhone, iPad, Apple TV                       | Native app                                   |
| Other TV players                             | Connect through the Xtream-compatible output |

## Sources

- Xtream-compatible services
- Network TV tuners (HDHomeRun)
- Your own film and series folders

Canapp includes no channels, no films and no subscriptions, and does not
recommend any.

## How it works

```
   Subscription A   Subscription B   TV tuner   Your files
          └───────────────┴──────┬──────┴───────────┘
                                 │
                          Canapp server
              ┌──────────────────┼──────────────────┐
          Catalogue           Streams            Profiles
        match, merge,      count, share,      progress, languages,
          guide           rewind, record        suggestions
              └──────────────────┼──────────────────┘
                                 │
         Browser · Samsung · Android · Apple · other players
```

The server does the thinking, so the apps stay light and behave the same way
everywhere. Browsing never waits for a source: Canapp searches its own catalogue,
which is refreshed in the background.

## Made for small machines

The target is a 2-core server with 4 GB of memory, Intel, AMD or ARM, such as a
small NAS or an inexpensive cloud server.

Canapp does not convert video. It chooses, among the versions that exist, one your
device can play, and only converts sound or repackages the file when needed. The
trade-off is that a video with no compatible version will not play on that
device. Video conversion may come later as an option.

## Privacy

- Everything stays on your server. No account with us, no tracking.
- Subscription logins are encrypted and never shown again in the app. The key is
  in a file next to the catalogue (`canapp.db.key`): keep it out of the copies you
  make of the catalogue, and safe, because logins cannot be read without it.
- Posters and descriptions come from TMDB, using your own free key. TMDB then sees
  which titles your server asks about, but not who watches what. Suggestions use
  titles similar to those watched: the server asks about these without saying why
  or for whom.

## What Canapp is not

- **Not a source of content.** You bring your own.
- **Not a replacement for DRM-protected apps.** Services such as Netflix or
  Canal+ cannot play inside Canapp.
- **Not a music, photo or book library.** Jellyfin does that well.

## Roadmap

1. **Catalogue:** import, matching, merging, search
2. **Server:** streams, limits, version choice, Xtream-compatible output, so
   existing players can already be used
3. **Web app:** profiles, guide, continue watching
4. **Live rewind and catch-up**

The browser is the only app for now. Later:

5. **Android and Android TV**
6. **Samsung TV**
7. **iPhone, iPad and Apple TV**
8. **Offline downloads**

Later: recordings, and matches and events linked to their channel.

Each step must be useful on its own before the next one starts.

## Built with

Rust and SQLite for the server, FFmpeg for sound and repackaging, React for the
web and Samsung apps, Kotlin for Android, Swift for Apple. Code is written by AI
agents and checked by automated tests against a simulated source, then on real
devices.

## Legal

Canapp is a player and organiser. You are responsible for having the right to
watch, record or download what you connect to it.

This product uses the TMDB API but is not endorsed or certified by TMDB. TMDB's
free key is for non-commercial use. Where titles can be streamed comes from
JustWatch, through TMDB.

## Licence

The server is under the [AGPL-3.0](LICENSE). The apps, starting with `web`, are under
the [MPL-2.0](web/LICENSE).
