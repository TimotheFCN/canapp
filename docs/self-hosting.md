# Self-hosting

Canapp is one program, `canapp`, that keeps its catalogue in a SQLite file and
serves the API and the web app. This page covers building it, running it for a
household, and looking after it.

> Canapp is in early development. Keep it on your home network or a private one
> (a VPN such as WireGuard or Tailscale) rather than on the open internet.

## What it needs

- A small machine is enough: 2 cores and 4 GB of memory, Intel, AMD or ARM, such
  as a small NAS or an inexpensive cloud server. Canapp never converts video,
  only sound, so it needs no graphics card.
- [FFmpeg](https://ffmpeg.org) (`ffmpeg` and `ffprobe`) on the `PATH`.
- Linux or macOS.
- Some free space in the temporary folder (`TMPDIR`): video being watched is
  kept there and deleted when it ends.
- Free space next to the catalogue for the films on their way to a
  device. The server always leaves 5 GB free.

## Build

There are no prebuilt releases yet. To build, you need
[Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 24 with pnpm
(`corepack enable`):

```sh
git clone https://github.com/TimotheFCN/canapp.git && cd canapp
pnpm install
pnpm build
```

This gives the server, `target/release/canapp`, and the web app, `apps/web/dist`.
Both can be copied to another machine of the same kind, for example
`/opt/canapp/canapp` and `/opt/canapp/web`.

## Run

```sh
canapp --db /var/lib/canapp/canapp.db serve --listen 0.0.0.0:8100 --pages /opt/canapp/web
```

The catalogue and the key that encrypts logins are created the first time.
`--listen 0.0.0.0:8100` makes the server reachable from other devices; by
default it only answers on the machine itself. `canapp serve --help` lists the
options.

Then open the address in a browser:

1. Create the first account. It administers the server, and it is the only one
   that does.
2. In **Settings → Administration**, add your subscription: its address,
   username, password and the number of screens it allows. Canapp never opens
   more streams than that.
3. Still in the administration, connect TMDB for posters and descriptions. It
   needs a free account. A large catalogue takes about half an hour to be
   described, and can be used meanwhile.
4. Add accounts for the others: one per person, or one shared account with a
   profile for each person.

A television or a phone signs in with a short code typed on a device that is
already signed in, in **Settings → Connect a device**.

### As a service

With systemd, `/etc/systemd/system/canapp.service`:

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

Stopping the service ends the streams and deletes the video being watched.

## Your data

Two files hold everything, next to each other by default:

- `canapp.db` (with `canapp.db-wal` and `canapp.db-shm` while it runs): the
  catalogue, accounts, profiles, what each person watched.
- `canapp.db.key`: the key that encrypts subscription logins and the TMDB key.

`canapp.db.downloads`, a folder, only holds films on their way to a device. It needs
no backup.

Back up the catalogue with `sqlite3 canapp.db ".backup canapp-backup.db"` while
the server runs. Keep a copy of the key somewhere else and safe: without it,
logins cannot be read and have to be given again; with it, anyone who has the
catalogue can read them.

## Command line

The same program manages the catalogue: resetting a forgotten password, adding
or removing a source from a script, reporting what the matching did.
`canapp --help` lists the commands. They take `--db` like `serve`.

## Update

```sh
git pull
pnpm install
pnpm build
```

Then copy the new files and restart the server. The catalogue is upgraded when
the new version starts; back it up first.
