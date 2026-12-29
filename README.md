<div align="center">
  <img src="apps/web/public/icon-192.png" width="88" alt="">
  <h1>Canapp</h1>
  <p><strong>Your live TV, films and series in one place, on every screen.</strong></p>
  <p>
    <a href="docs/quick-start.md">Quick start</a> ·
    <a href="#what-you-get">What you get</a> ·
    <a href="#questions">Questions</a> ·
    <a href="#for-developers">For developers</a>
  </p>
</div>

![The home page of Canapp: a film to watch, and what was started](docs/images/home.webp)

You pay for a TV subscription, and you get a list of 50,000 entries: the same film eight
times, channels with names like `FR | 4K | HEVC`, and an app per device that knows nothing of
the others.

Canapp is a free, open-source server that you run at home. Give it your subscriptions, and
everyone in the house gets a streaming service that looks and works like one. **You press
play, and the right thing plays.**

## What you get

- **One film, one poster.** Eight copies in four qualities and three languages become one
  title. Canapp plays the best one for your screen and your language, and switches to another
  if it fails.
- **Live TV that feels like TV.** What is on now, what is on tonight, a full guide. Pause,
  start the programme again, or go back days when your provider keeps them.
- **Something to watch tonight.** Suggestions from what you watch, what is popular this week,
  and films and series by the platform they come from.
- **A place for each person.** Profiles with their own list, languages and suggestions. Start
  in the living room, carry on in bed.
- **Safe for children.** A kids profile only shows what is rated for them, and a PIN keeps
  them in it.
- **Several subscriptions, one library.** They complete each other and back each other up.
  Canapp never opens more streams than you pay for, and people watching the same channel share
  one.
- **Films for the train.** Keep films, episodes or whole seasons on your iPhone or iPad.
- **Yours.** It runs on your machine: no account with us, no ads, no tracking.

| Live TV, with what is on                                                  | Every version, behind one poster                                                       |
| ------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| ![Channels with their programme and how far it is](docs/images/live.webp) | ![The languages and qualities of a film, in one short menu](docs/images/versions.webp) |

<div align="center">
  <img src="docs/images/phone.webp" width="720" alt="Canapp on a phone: films, a film, live TV">
</div>

## Get started

You need a subscription to an **Xtream-compatible** service (a server address, a username and a
password), and a machine that stays on with [Docker](https://docs.docker.com/get-started/get-docker/):
a NAS, a mini PC, an old laptop or a Raspberry Pi 4. It needs no graphics card, as Canapp
never converts video.

```sh
mkdir canapp && cd canapp
curl -O https://raw.githubusercontent.com/TimotheFCN/canapp/main/compose.yaml
docker compose up -d
```

Open `http://<address of the machine>:8100`, create your account, and add your subscription.
The **[quick start](docs/quick-start.md)** goes through it step by step, up to the television.

## On your screens

| Screen                                       | How                                                                            |
| -------------------------------------------- | ------------------------------------------------------------------------------ |
| Computer, phone, tablet                      | In the browser. On a phone, add it to the home screen and it opens like an app |
| Android phone, tablet, Android TV, Google TV | [Native app](apps/android), not in the store yet: build it yourself            |
| iPhone, iPad, Apple TV                       | [Native app](apps/apple), not in the store yet: build it yourself, on a Mac    |

Next: Samsung TV, recordings, downloads on Android, TV tuners and your own files, and the use
of Canapp from other TV players.

## Questions

**Does Canapp come with channels or films?**
No. It includes none, sells none and recommends none. You bring your own subscription, and you
are responsible for having the right to watch what you connect.

**Can I watch Netflix or Disney+ in it?**
No, protected services only play in their own apps. Canapp tells you which of _your_ films and
series are also on them, which is a good way to find something to watch.

**I have an M3U link. Does it work?**
Often. If it looks like `http://server/get.php?username=…&password=…`, it holds the three things
Canapp asks for. Plain playlists are not supported.

**How is it different from Jellyfin or Plex?**
They are made for files you own, and they are great at it. Canapp is made for subscriptions: live
TV, very large catalogues, many copies of the same thing, and a limited number of streams.

**Can I use it away from home?**
Yes, through a private network such as Tailscale or WireGuard.
[Self-hosting](docs/self-hosting.md#away-from-home) says how. Do not put it on the open internet.

**What leaves my server?**
Requests to your provider, and to [TMDB](https://www.themoviedb.org) for posters and descriptions
if you connect it. TMDB sees which titles are asked about, and your devices load the posters from
it, but it gets no profile and no history. Subscription logins are encrypted.

**Which languages does it speak?**
English and French.

**Something is wrong. Where do I say so?**
In the [issues](https://github.com/TimotheFCN/canapp/issues). For a security problem, see
[SECURITY.md](SECURITY.md).

## For developers

A Rust server turns the sources into one catalogue and relays the streams; thin apps in React,
Kotlin and Swift show what it returns. You can work on it without any subscription: a pretend one
is included.

```sh
git clone https://github.com/TimotheFCN/canapp.git && cd canapp
pnpm install
pnpm dev      # pretend provider, server and web app on http://127.0.0.1:5180
```

This needs Rust, Node.js 24 with pnpm, and FFmpeg. [CONTRIBUTING.md](CONTRIBUTING.md) has the
commands and the conventions. How it works, and why:

- [Architecture](docs/architecture.md)
- [Sources and catalogue](docs/catalogue.md): from 50,000 entries to clean titles
- [Streams and playback](docs/streaming.md): stream limits, version choice, the path to the player
- [Accounts and profiles](docs/accounts.md)
- [Interface](docs/web-app.md): the principles of every screen
- [Measurements](docs/measurements.md) with a real source

## Licence and credits

The server and the development tools are under the [AGPL-3.0](LICENSE). The apps and the packages
they share (`apps/`, `packages/`) are under the [MPL-2.0](apps/web/LICENSE).

This product uses the TMDB API but is not endorsed or certified by TMDB. TMDB's free key is for
non-commercial use. Where titles can be streamed comes from JustWatch, through TMDB. The pictures
on this page show films in the public domain and invented channels.
