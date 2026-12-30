# Quick start

From nothing to television in the living room, in five steps. You need:

- **A machine that stays on**, with [Docker](https://docs.docker.com/get-started/get-docker/):
  a NAS, a mini PC, an old laptop, a Raspberry Pi 4 or 5 with a 64-bit system. 2 cores and
  4 GB of memory are enough.
- **Your subscription**: the server address, username and password from your provider, for
  an Xtream-compatible service. If you only have a link such as
  `http://server:8080/get.php?username=ana&password=1234`, they are in it: the address is
  `http://server:8080`, the username `ana` and the password `1234`.

## 1. Start Canapp

On that machine:

```sh
mkdir canapp && cd canapp
curl -O https://raw.githubusercontent.com/TimotheFCN/canapp/main/compose.yaml
docker compose up -d
```

If your NAS asks for a Compose file in its own interface, paste
[this one](../compose.yaml).

## 2. Create your account

On any device at home, open `http://<address of the machine>:8100`, for example
`http://192.168.1.20:8100`. The first account administers the server, so create it right
away.

## 3. Add your subscription

In **Settings → Administration → Add subscription**, give the address, username and
password. **Simultaneous screens** is how many your provider allows: Canapp never opens
more. With several accounts, **Available to** can keep it for some of them.

Channels, films and series appear within a minute or so.

## 4. Get posters and descriptions

Still in the administration, choose **Connect TMDB** and follow the steps: it takes a free
account and a key to copy. Without it, there are no suggestions and no kids profile, and
descriptions are only what your provider gives.

A large catalogue takes about half an hour to be described. You can watch meanwhile.

## 5. Bring everyone in

- **People**: in **Accounts**, add an account for each person, or a shared one with a profile
  for each. Then open an account in the list to limit its screens, or to choose whether it can add
  its own subscriptions.
- **Phones**: open the same address, then add the page to the home screen, from the share menu
  on an iPhone or the browser's menu on Android.
- **Televisions and other devices**: choose **Use a code** on the new device, and type it on
  one that is signed in, in **Settings → Connect a device**.

That's it. Enjoy!

## If something is wrong

- **The page does not open.** Check that Canapp runs with `docker compose ps`, that the device
  is on the same network, and that no firewall blocks port 8100.
- **"Update failed" next to the subscription.** Check the address, with `http://` and its port,
  and that the subscription is active. `docker compose logs` says more.
- **"All your screens are in use".** Someone is watching, here or in another app with the same
  login. The message says who, if it is someone of your account.
- **A film does not play in the browser.** Some 4K films are in a format (HEVC) that some
  browsers cannot show. Choose Full HD in **Language and quality**, or use another browser.
- **You forgot the administrator's password.** This prints a new one:
  `docker compose exec canapp canapp reset-password`

Next: [updates, backups, and watching away from home](self-hosting.md).
