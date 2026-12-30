# Accounts and profiles

## Accounts

| Kind                                       | People           | Administers the server |
| ------------------------------------------ | ---------------- | ---------------------- |
| Administrator: the first account, only one | One profile      | Yes                    |
| Personal                                   | One profile      | No                     |
| Shared                                     | Several profiles | No                     |

- Only the administrator adds accounts. A personal account can become shared, not
  the other way round.
- Every address of the API, streams included, needs a signed-in device, except
  signing in. A request that names a profile of another account, and any
  administration address for the others, answers "not found".
- Accounts know nothing of each other: one server can serve people who do not know each
  other. The names of profiles, what is watched, and [the subscriptions added by an
  account](catalogue.md#sources-and-ownership) stay in it. The administrator sees the
  accounts, and how many profiles, devices and subscriptions each has.
- For each account, the administrator chooses which of the server's subscriptions it uses,
  [how many screens](streaming.md#slots) it has at once, and whether it may add its own; by
  default all, no limit, and yes.
- A device stays signed in. It holds a random cookie; the server only keeps its
  SHA-256. Passwords are kept as Argon2 hashes.
- A new device can show a six-digit code instead, valid for 10 minutes. Someone
  types it on a signed-in device; the administrator can do it for any account.
- The password is asked again, if it was not given in the last 15 minutes, to
  connect or sign out another device, change the password, add or change a subscription, or
  administer.
- Signing out an iPhone or iPad deletes what it downloaded, at once or the next time
  it reaches the server.
- After 5 wrong passwords a name, whether it exists or not, waits 5 seconds, then up to 80. A new password
  from the administrator signs out all devices of that account.

## Continue watching

Stored on the server, per profile and per title or episode.

- Apps report the position every 10 seconds and when the player closes. A title is
  kept from 15 seconds in, and finished at 93 %, about when the credits start.
- One row, most recent first, one card per film or series. After a finished
  episode, the card shows the next one, and comes back when there is a new one.
  Finished films leave the row, and any card can be removed.
- Channels are not in it, live or in the past: the row is for what one means to
  finish.
- When two devices disagree, the most recent viewing wins, not the furthest
  position. Offline viewing is sent with the time it happened.
