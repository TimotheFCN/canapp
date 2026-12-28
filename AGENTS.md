# Working on Canapp

Canapp is a self-hosted live TV, film and series service: a Rust server
(`server/`) that turns subscriptions into one catalogue and relays streams, and
thin apps (`apps/`) that show what it returns. `packages/api` is the contract
between them; `tools/fake-provider` stands in for real sources. `docs/` explains
behaviour and the reasons for it.

## Commands

From the repository root, with pnpm (never npm or yarn):

- `pnpm check`: formatting, lints and type checks for TypeScript and Rust. Must pass.
- `pnpm check:android`: the same for the Android app, with its tests. Needs JDK 21 and the Android SDK.
- `pnpm check:apple`: the same for the Apple app. Needs a Mac with Xcode; give it your own simulator in `CANAPP_SIMULATOR`.
- `pnpm fix`: formats and applies safe fixes.
- `pnpm test`: all tests. Prefer one file while iterating: `cargo test -p canapp --test <file>`.
- `pnpm api`: after changing the server's API. Never edit what it writes by hand: `packages/api/openapi.json`, `src/schema.ts`, the Android app's `Api.kt` and the Apple app's `API.swift`.
- `pnpm dev`: fake provider, server and web app on http://127.0.0.1:5180.

The machine may be shared: stop the servers you start.

## Rules

- The server decides, the apps show. Logic about versions, languages, rights or
  stream limits belongs in the server.
- No country, provider or channel name in code: naming rules are data, in `rules.toml`.
- Never use a real subscription, login or TMDB key in tests or docs.
- Interface texts exist in every language of the app (`apps/web/src/i18n`, `res/values*`
  on Android, `Localizable.xcstrings` on Apple). Use the words a streaming app
  would use, without explanatory sentences.
- The web player has deliberate workarounds for Safari and iOS: read its comments
  before simplifying it.
- Comments say why. Do not restate the code or describe your change in comments.
- Update the `docs/` page whose behaviour you change, in the same change.
- Commit messages are one sentence about what changes for the person using
  Canapp, in the style of `git log`.
