# Architecture

A self-hosted live TV, film and series service with a simple, polished
experience on every screen. It ships with no content, no playlists and no
provider names: people add their own sources and are responsible for them.

## Overview

```
   Subscription A   Subscription B   TV tuner   Your files
          └───────────────┴──────┬──────┴───────────┘
                                 │
                          Canapp server
              ┌──────────────────┼──────────────────┐
          Catalogue           Streams            Profiles
        match, merge,      count, share,      progress, languages,
          guide           rewind, record        suggestions
              └──────────────────┼──────────────────┘
                                 │  HTTP API (packages/api/openapi.json)
         Browser · Samsung · Android · Apple · other players
```

**The server makes the decisions and the apps stay thin.** It imports what the
sources offer, matches it into one catalogue, decides which version to play, and
relays the stream. An app asks it what to show and what to play, and never talks
to a source. So every app behaves the same way, and a new app is mostly
interface.

**Browsing never waits for a source.** Canapp searches its own catalogue, which is
refreshed in the background. Sources are slow, limited in connections, and often
down.

**Video is never converted.** Among the versions that exist, the server picks one
the device can play, and only converts sound or repackages the file when needed.
A small machine is enough; the trade-off is that a video with no compatible
version does not play on that device.

## Stack

| Part                   | Choice                                                      |
| ---------------------- | ----------------------------------------------------------- |
| Server                 | Rust, axum, SQLite, FFmpeg                                  |
| Web app                | TypeScript, React, hls.js                                   |
| Android phone and TV   | Kotlin, Compose, Media3                                     |
| iPhone, iPad, Apple TV | Swift, SwiftUI, AVPlayer                                    |
| Samsung TV             | TypeScript, React, AVPlay; its own interface for the remote |

Target: a server with 2 cores and 4 GB of memory, Intel, AMD or ARM, without
video hardware.

## The API

The server describes its HTTP API with OpenAPI, generated from its own types.
`pnpm api` writes that description to `packages/api`, with the TypeScript types
of the web app, the Kotlin client of the Android app and the Swift client of the
Apple app. The API is the only contract between the server and the apps.

Every address needs a signed-in device, except signing in. Streams are HLS
playlists that the server writes as the video arrives.

## Data

Everything is in one SQLite file. Entries are stored as sources give them; titles
and versions are computed from them and can be rebuilt at any time, so a better
matching rule applies to the whole catalogue at once. The schema is upgraded
step by step when the server starts.

Subscription logins and the TMDB key are encrypted with a key kept in its own
file, so a copy of the database alone reveals nothing.

What someone may see is decided in one place: the connection that reads the
database knows who asks, and its views only contain what this person may see.
See [Sources and catalogue](catalogue.md#sources-and-ownership).
