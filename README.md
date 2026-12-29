<div align="center">
  <img src="apps/web/public/icon-192.png" width="80" alt="">
  <h1>Canapp</h1>
  <p>Self-hosted server and apps for live TV, films and series from Xtream-compatible subscriptions.</p>
</div>

![Home page](docs/images/home.webp)

Canapp merges one or more subscriptions into a single library and streams it to every device in the
household, with native apps for televisions, phones and tablets. It does not include any channels,
films or subscriptions.

## Features

**Library**

- Duplicate entries merged into one title, across qualities, languages and subscriptions
- Posters, descriptions, cast and suggestions from TMDB
- TV guide, with pause, restart and past programmes when the provider keeps them

**Playback**

- Automatic choice of the best version for the device and the preferred language
- Failover to another version or subscription when a source stops working
- Stream limits enforced per subscription, with one stream shared by all viewers of a channel

**Household**

- Personal and shared accounts, with a profile for each person
- Watch progress that follows each profile from one device to another
- PIN codes and a kids mode
- Interface in English and French

Canapp is fast and light. It never transcodes video, needs no graphics card, and handles very large
catalogues on modest hardware ([measurements](docs/measurements.md)).

## Apps

### Android TV and Google TV

Designed for the remote, with quick channel changes and sign-in by code instead of a password.

![Home and live TV on Android TV](docs/images/tv.webp)

### iPhone and iPad

Offline downloads, picture in picture, AirPlay and HDR.

![Home, live TV, the film library and a film on iPhone](docs/images/iphone.webp)

### Supported platforms

| Platform                                               | Requires          | Availability             |
| ------------------------------------------------------ | ----------------- | ------------------------ |
| Web                                                    | A recent browser  | Included with the server |
| [Android TV, Google TV, phones, tablets](apps/android) | Android 8         | Build from source        |
| [iPhone, iPad, Apple TV](apps/apple)                   | iOS 26 or tvOS 26 | Build from source        |
| Samsung TV                                             |                   | Planned                  |

The native apps are not in the app stores yet. On a phone, the web app can be added to the home screen.

## Installation

Requires [Docker](https://docs.docker.com/get-started/get-docker/).

```sh
mkdir canapp && cd canapp
curl -O https://raw.githubusercontent.com/TimotheFCN/canapp/main/compose.yaml
docker compose up -d
```

Open `http://<server address>:8100` and follow the [quick start](docs/quick-start.md). Updates, backups
and remote access are covered in [self-hosting](docs/self-hosting.md).

Canapp is designed for a home network or a VPN. Do not expose it to the internet.

## Limitations

Recordings, M3U playlists, TV tuners and local files are not supported.

## Development

Requires Rust, Node.js 24 with pnpm, and FFmpeg. A fake provider is included, so no subscription is
needed.

```sh
pnpm install
pnpm dev
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [architecture](docs/architecture.md).

## License

The server and tools are licensed under [AGPL-3.0](LICENSE), the apps and shared packages under
[MPL-2.0](apps/web/LICENSE).

This product uses the TMDB API but is not endorsed or certified by TMDB. Streaming availability data is
provided by JustWatch. Screenshots show public domain films.
