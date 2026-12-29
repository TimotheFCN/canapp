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
- A device stays signed in. It holds a random cookie; the server only keeps its
  SHA-256. Passwords are kept as Argon2 hashes.
- A new device can show a six-digit code instead, valid for 10 minutes. Someone
  types it on a signed-in device; the administrator can do it for any account.
- The password is asked again, if it was not given in the last 15 minutes, to
  connect or sign out another device, change the password, or administer.
- Signing out a phone or a tablet deletes what it downloaded, at once or the next time
  it reaches the server.
- After 5 wrong passwords an account waits 5 seconds, then up to 80. A new password
  from the administrator signs out all devices of that account.

## Continue watching

Stored on the server, per profile and per title or episode.

- Apps report the position regularly, and on pause, stop and app switch.
- Started: after 2 minutes. Finished: when the credits start if known, otherwise
  at 92 % for films and episodes. Values are settings, not constants.
- One row, most recent first, one card per film or series. After a finished
  episode, the card shows the next one. Finished films leave the row.
- When a new episode arrives for a series the profile was up to date with, the
  series comes back into the row.
- The user can remove a card, and mark anything watched or unwatched, including a
  whole season.
- Store position and duration. Versions can differ in length (other cut, other
  frame rate): scale the position when the lengths are close, otherwise resume a
  little earlier and say so.
- Recordings are resumable too. Channels are not, live or in the past: the row is
  for what one means to finish.
- Conflicts between devices: the most recent viewing wins, not the furthest
  position. Offline viewing is sent with the time it happened.
- Import of watched history from Jellyfin, matched by metadata ID.
