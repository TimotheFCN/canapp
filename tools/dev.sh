#!/usr/bin/env bash
# Starts everything needed to work on Canapp without a real subscription:
# the fake provider (:8200), the server (:8100) and the web app with hot reload (:5180).
# Data lives in .dev/ at the repository root; delete that folder to start over.
set -euo pipefail
cd "$(dirname "$0")/.."

db=.dev/canapp.db
mkdir -p .dev

cargo build -q -p canapp -p fake-provider
trap 'kill $(jobs -p) 2>/dev/null' EXIT

cargo run -q -p fake-provider &
for _ in $(seq 50); do curl -so /dev/null http://127.0.0.1:8200/ && break; sleep 0.2; done

if [ ! -e "$db" ]; then
  echo '{"name": "Fake provider", "url": "http://127.0.0.1:8200", "username": "someone",
         "password": "not-a-secret", "market": "fr", "streams": 1}' |
    cargo run -q -p canapp -- --db "$db" add-source
fi

cargo run -q -p canapp -- --db "$db" serve --local-sources &
pnpm --filter @canapp/web dev
