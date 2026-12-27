# Canapp server

The `canapp` crate: one program that imports sources, keeps the catalogue in
SQLite, serves the HTTP API and the web app, and relays streams through FFmpeg.

```sh
cargo run -p canapp -- --help                  # the command line
cargo run -p canapp -- serve --pages apps/web/dist
cargo test -p canapp                            # all server tests, about 30 s
cargo test -p canapp --test playing             # one file
```

- [Architecture → The server](../docs/architecture.md#the-server) maps `src/`.
- `src/catalogue/rules.toml` holds the naming rules of sources: countries,
  qualities, languages, adult categories. A country is a line; no country or
  provider is named in the code.
- After changing a route or a type the API exposes, run `pnpm api` from the
  repository root and commit `packages/api`.
- Tests in `tests/` run the real server against `tools/fake-provider` and never
  use a real subscription.
