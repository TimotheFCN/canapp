# Canapp

**Your live TV, films and series in one place, on every screen.**

Canapp is a free, open-source home media service. You connect the sources you
have: a TV subscription, an aerial tuner, your own films. Canapp turns them into
one clean catalogue, with a TV guide, a profile for each person and apps that
simply play what you choose.

> **Status: early development.** The server and the web app work, but few people
> have tried them: keep them on your home network or a private one. The
> [roadmap](docs/roadmap.md) says what exists today and what comes next.

## Why

Media servers are great for files you own, but struggle with live TV and very
large online catalogues. TV player apps are fast, but each device is on its own.
Neither deals well with the same film listed eight times.

Canapp has one goal: **you press play, and the right thing plays.**

## What it does

- **One title, one card.** The same film from three sources in four qualities is
  one card. Canapp picks the version that suits your screen, your language and
  your connection, and tries the next one if it fails. You can still choose
  yourself.
- **Something to watch tonight.** Suggestions computed on your server from what
  each person watches, what is popular now, and films and series by the platform
  they come from (Netflix, Disney+, Canal+…) in your country.
- **Live TV that feels like TV.** A full guide, programmes found by name, pause
  and drag back to any moment across programmes, for days when the source keeps
  them.
- **A space for each person.** Accounts and profiles, children's profiles that
  only show what is rated for them, PINs, preferred audio and subtitle languages,
  and continue watching on every device. A new TV signs in with a short code.
- **Films for the train.** Keep films, episodes or whole seasons on an iPhone or iPad.
- **Several sources, one catalogue.** Sources fill each other's gaps and back
  each other up. A subscription can be for the whole household or one account.
- **No surprise cut-offs.** Canapp counts the streams each subscription allows,
  shares a channel between everyone watching it, and never interrupts someone to
  make room.

Canapp includes no channels, no films and no subscriptions, and does not
recommend any. It reads Xtream-compatible services today; network tuners
(HDHomeRun) and your own folders are planned.

## Screens

| Screen                                       | App                                 | State                   |
| -------------------------------------------- | ----------------------------------- | ----------------------- |
| Any web browser                              | Web app, served by the server       | Available               |
| Android phone, tablet, Android TV, Google TV | [Native app](apps/android)          | Built, not released yet |
| iPhone, iPad, Apple TV                       | [Native app](apps/apple)            | Built, not released yet |
| Samsung TV                                   | TV app                              | Planned                 |
| Other TV players                             | Through an Xtream-compatible output | Planned                 |

## Get started

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 24 with
pnpm (`corepack enable`), and [FFmpeg](https://ffmpeg.org).

```sh
git clone https://github.com/TimotheFCN/canapp.git && cd canapp
pnpm install
pnpm build
target/release/canapp serve --pages apps/web/dist
```

Open http://127.0.0.1:8100. The first account you create administers the
server; add your subscription in **Settings → Administration**. Posters and
descriptions need a free [TMDB](https://www.themoviedb.org/settings/api) key,
given in the administration too.

[Self-hosting](docs/self-hosting.md) covers running Canapp as a service,
backups, the command line and updates.

## Contributing

Contributions are welcome. To work on Canapp without a subscription:

```sh
pnpm install
pnpm dev
```

This starts a fake provider, the server and the web app with hot reload on
http://127.0.0.1:5180. Read [CONTRIBUTING.md](CONTRIBUTING.md) for the layout of
the repository, the commands and the conventions.

## Documentation

- [Self-hosting](docs/self-hosting.md)
- [Architecture](docs/architecture.md): how the parts fit together
- [Sources and catalogue](docs/catalogue.md): from source entries to titles
- [Streams and playback](docs/streaming.md): stream limits, version choice, the path to the player
- [Accounts and profiles](docs/accounts.md)
- [The web app](docs/web-app.md): interface principles
- [Measurements](docs/measurements.md) with a real source
- [Roadmap](docs/roadmap.md)

## Privacy

- Everything stays on your server. No account with us, no tracking.
- Subscription logins are encrypted and never shown again in the app. The key is
  in a file next to the catalogue (`canapp.db.key`): keep it out of the copies you
  make of the catalogue, and safe, because logins cannot be read without it.
- Posters and descriptions come from TMDB, using your own free key. TMDB then
  sees which titles your server asks about, but not who watches what.

## What Canapp is not

- **Not a source of content.** You bring your own.
- **Not a replacement for DRM-protected apps.** Services such as Netflix or
  Canal+ cannot play inside Canapp.
- **Not a music, photo or book library.** Jellyfin does that well.

## Legal

Canapp is a player and organiser. You are responsible for having the right to
watch, record or download what you connect to it.

This product uses the TMDB API but is not endorsed or certified by TMDB. TMDB's
free key is for non-commercial use. Where titles can be streamed comes from
JustWatch, through TMDB.

## Licence

The server and the development tools are under the [AGPL-3.0](LICENSE). The apps
and the shared packages they use (`apps/`, `packages/`) are under the
[MPL-2.0](apps/web/LICENSE).
