<div align="center">
  <img src="apps/web/public/icon-192.png" width="88" alt="">
  <h1>Canapp</h1>
  <p>A small server that turns your TV subscriptions into one clean library,<br>and plays it on every screen in the house.</p>
  <p>
    <a href="docs/quick-start.md">Quick start</a> ·
    <a href="#what-it-does-differently">What it does differently</a> ·
    <a href="#speed">Speed</a> ·
    <a href="#for-developers">For developers</a>
  </p>
</div>

![The home page of Canapp](docs/images/home.webp)

An Xtream subscription is a raw list, often of more than 100,000 entries:
`FR | Metropolis (1927) 4K`, `|FR| Metropolis FHD`, `EN - Metropolis (VOST)`, and so on for every film. Most player apps
show you that list and leave the sorting to you, separately on each device.

Canapp sorts it once, on a machine at home. You get films, series and channels, with profiles,
a guide, and the same place in the same film on every device.

It is free and open source, and comes with no channels, films or subscriptions.

## What it does differently

**It merges duplicates, and checks its work.** All the copies of a film become one title, across
subscriptions. On the catalogue we test with, 107,000 film entries are 62,700 films. Providers
also attach wrong TMDB IDs, so Canapp compares each one with the name and the year before trusting
it: it threw out 1,247 of them there. If a file turns out to have the wrong length once it plays,
it moves on to another copy.

**It picks the file for you, and replaces it when it breaks.** Language first, then the best
picture your screen can show. When a stream dies in the middle of a film, the player asks for
another copy while it shows what it already received. You can still choose a version yourself.

![The languages and qualities of a film, in one menu](docs/images/versions.webp)

**It knows how many streams you pay for.** Going over the limit gets streams refused or cut off.
Canapp counts connections, waits for one to close before it opens the next, and uses a single one
for everybody watching the same channel. If none is left, it tells you who is watching.

**Going back on a channel is one timeline.** Drag to 20:50, or to yesterday evening, across
programmes, for as long as your provider keeps them. The time on the screen is read from the
stream itself, so it is the time of the picture you see.

![Live TV: what is on each channel now](docs/images/live.webp)

**The kids profile starts from nothing.** It shows only films and series with a known family
rating. An unrated title stays out, and so do all channels, because providers file anything under
"kids".

There is also what you would expect: accounts and profiles with a PIN, suggestions, tonight's
programmes, search by actor, sign-in on a TV with a code, and downloads on iPhone and iPad.

<div align="center">
  <img src="docs/images/phone.webp" width="720" alt="Canapp on a phone: films, a film, live TV">
</div>

## Speed

Canapp never converts video. It passes the picture through as it is and only converts the sound
when a device needs it, so it runs without a graphics card. Browsing reads a local database and
never waits for your provider.

Measured on two cores of a laptop, with a catalogue of real size:

|                                                        | Time                                |
| ------------------------------------------------------ | ----------------------------------- |
| Import and sort 143,000 entries and 130,000 programmes | 6.5 s, plus the provider's download |
| Search in 89,000 titles                                | 4 to 6 ms                           |
| Home page, with its suggestions                        | 0.2 s                               |
| Play a Full HD film, converting its 5.1 sound          | under 2 % of one core               |

With a real provider, a channel starts in 1.6 s and a film in 3 to 4 s, much of it spent waiting for
the provider. The server is one 26 MB program written in Rust, and the whole code of the web app is
350 KB to download. [How this was measured](docs/measurements.md).

## Install

You need [Docker](https://docs.docker.com/get-started/get-docker/) on a machine that stays on, and
the server address, username and password of an Xtream-compatible subscription.

```sh
mkdir canapp && cd canapp
curl -O https://raw.githubusercontent.com/TimotheFCN/canapp/main/compose.yaml
docker compose up -d
```

Then open `http://<address of the machine>:8100`. The [quick start](docs/quick-start.md) covers the
rest, including posters and televisions, and [self-hosting](docs/self-hosting.md) covers updates,
backups and access from outside.

## Where it runs

The web app works in a recent browser, on a computer, tablet or phone.

There are native apps for [Android and Android TV](apps/android) and for
[iPhone, iPad and Apple TV](apps/apple). They are not in the stores yet, so for now you have to
build them yourself.

## What it doesn't do

- Play your own files. If that is most of what you watch, use Jellyfin.
- Read plain M3U playlists or TV tuners. An M3U link of the form
  `http://server/get.php?username=…&password=…` is fine: it contains the login Canapp asks for.
- Record.
- Convert a video your device cannot play. It looks for another copy instead, and there may be none.
- Face the open internet. Keep it on your home network or behind a VPN.

Samsung TV, recordings, downloads on Android, tuners and local files are planned.

## Privacy

There is no account with us and no tracking. Your server talks to your provider, and to
[TMDB](https://www.themoviedb.org) if you want posters and descriptions. TMDB sees which titles are
asked about, and your devices load the posters from it. It is not told who watches what.
Subscription logins are encrypted on disk.

You are responsible for having the right to watch what you connect.

## For developers

The server is in Rust. The apps are in React, Kotlin and Swift, and mostly show what the server
decides. A pretend provider is included, so you can work on Canapp without a subscription:

```sh
git clone https://github.com/TimotheFCN/canapp.git && cd canapp
pnpm install
pnpm dev      # pretend provider, server and web app on http://127.0.0.1:5180
```

You need Rust, Node.js 24 with pnpm, and FFmpeg. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and
the [architecture](docs/architecture.md). The other pages explain the decisions behind
[the catalogue](docs/catalogue.md), [playback](docs/streaming.md), [accounts](docs/accounts.md) and
[the interface](docs/web-app.md).

## Licence and credits

The server and the development tools are under the [AGPL-3.0](LICENSE). The apps and the packages
they share (`apps/`, `packages/`) are under the [MPL-2.0](apps/web/LICENSE).

This product uses the TMDB API but is not endorsed or certified by TMDB. TMDB's free key is for
non-commercial use. Where titles can be streamed comes from JustWatch, through TMDB. The pictures
on this page show public domain films and invented channels.
