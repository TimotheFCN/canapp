<div align="center">
  <img src="apps/web/public/icon-192.png" width="80" alt="">
  <h1>Canapp</h1>
  <p>Self-hosted server and apps for live TV, films and series from Xtream-compatible subscriptions.</p>
</div>

![Home page](docs/images/home.webp)

Canapp merges one or more subscriptions into a single library and streams it to every device in the
household. It does not include any channels, films or subscriptions.

## Features

- Duplicate entries merged into one title, across qualities, languages and subscriptions
- Automatic choice of the best version for the device and language, with failover during playback
- Stream limits enforced per subscription, with one stream shared by all viewers of a channel
- TV guide, pause, and rewind across past programmes when the provider keeps them
- Accounts and profiles with watch progress, suggestions, PIN codes and a kids mode
- Offline downloads on iPhone and iPad
- Interface in English and French

## Performance

Video is never transcoded, so no graphics card is needed. Measured on two laptop cores:

| Operation                                                         | Result                |
| ----------------------------------------------------------------- | --------------------- |
| Import of 143,000 entries and 130,000 programmes, once downloaded | 6.5 s                 |
| Search in 89,000 titles                                           | 4 to 6 ms             |
| Full HD playback                                                  | under 2 % of one core |

See [measurements](docs/measurements.md) for the method.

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

## Clients

| Platform                                       | Status                   |
| ---------------------------------------------- | ------------------------ |
| Web browsers                                   | Included with the server |
| [Android, Android TV, Google TV](apps/android) | Build from source        |
| [iPhone, iPad, Apple TV](apps/apple)           | Build from source        |
| Samsung TV                                     | Planned                  |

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
