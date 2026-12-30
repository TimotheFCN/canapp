# Self-hosting

Looking after a Canapp server. To install one, start with the [quick start](quick-start.md).

## Update

```sh
docker compose pull
docker compose up -d
```

The catalogue is upgraded when the new version starts, and cannot go back to an older one:
[back it up](#backup) first. `latest` is the newest release. To choose when to change, put a
version in `compose.yaml` instead, such as `ghcr.io/timothefcn/canapp:0.2.0`.

## Backup

Everything is in two files of the `/data` volume:

- `canapp.db`: the catalogue, accounts, profiles, what each person watched.
- `canapp.db.key`: the key that encrypts the subscription logins and the TMDB key.

```sh
docker compose stop
docker compose cp canapp:/data/. ./backup
docker compose start
```

Keep the key apart from the rest, and safe: without it, logins have to be given again; with it,
anyone who has the catalogue can read them. `canapp.db.downloads` only holds films on their way
to a device and needs no backup.

To restore, with the files in `./backup`:

```sh
docker compose down
docker compose run --rm --user 0 -v ./backup:/backup:ro --entrypoint sh canapp \
  -c 'rm -rf /data/* && cp -r /backup/. /data/ && chown -R 1000:1000 /data'
docker compose up -d
```

## Away from home

Canapp is made for a home network or a private one. The simplest way to watch from elsewhere is a
VPN such as [Tailscale](https://tailscale.com) or [WireGuard](https://www.wireguard.com) on the
server and on your devices: Canapp is then at the address the server has in the VPN, and nobody
else can reach it.

For a secure address (`https://`), put a reverse proxy in front, with a certificate your devices
accept. With [Caddy](https://caddyserver.com):

```
canapp.example.com {
	reverse_proxy 127.0.0.1:8100
}
```

Another proxy must send `X-Forwarded-Proto`, so that Canapp marks its cookies as secure, and must
not hold back responses: video is sent as it arrives.

## Space

Video being watched is kept in the container's temporary folder, and deleted when it ends. Films
on their way to an iPhone or iPad wait in `/data`; the server always leaves 5 GB free.

To keep the data in a folder of your choice rather than in a Docker volume, replace `canapp:/data`
with its path. It must belong to the user 1000: `sudo chown 1000:1000 <folder>`.

## Subscriptions on your own network

Subscriptions that people add for themselves can only be on the internet, so that nobody with an
account reaches your network through Canapp. Yours can be anywhere. If theirs should too, because you
trust everyone, set `CANAPP_LOCAL_SOURCES=true`.

## Command line

The same program manages the catalogue: a new password, a source added or removed from a script,
what the matching did.

```sh
docker compose exec canapp canapp --help
```

## Without Docker

You need Linux or macOS with [FFmpeg](https://ffmpeg.org) on the `PATH`, and, to build,
[Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 24 with pnpm (`corepack enable`):

```sh
git clone https://github.com/TimotheFCN/canapp.git && cd canapp
pnpm install
pnpm build
```

This gives the server, `target/release/canapp`, and the web app, `apps/web/dist`. Copy them, for
example to `/opt/canapp/canapp` and `/opt/canapp/web`, and create
`/etc/systemd/system/canapp.service`:

```ini
[Unit]
Description=Canapp
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=/opt/canapp/canapp serve --listen 0.0.0.0:8100 --pages /opt/canapp/web
Environment=CANAPP_DB=/var/lib/canapp/canapp.db
DynamicUser=yes
StateDirectory=canapp
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl enable --now canapp
journalctl -u canapp -f
```

By default, `canapp serve` only answers on the machine itself; `--listen 0.0.0.0:8100` opens it to
the network. To update, pull, build, copy the two again and restart.
